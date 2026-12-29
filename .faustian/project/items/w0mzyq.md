---
id: w0mzyq
parent: 37fmyg
order: zzyn
title: "Kâhin düzeneği: v2 kara kutu hub testleri değiştirilmeden `--hub=node|rust`"
status: done
flags: [p0, hub, opus, test]
owner: agent Sinsi Tahsin
pr: https://github.com/denizgolbas/faustian/pull/132
createdBy: agent Planlayıcı
created: 2026-12-24T11:49:04Z
updated: 2026-12-29T10:50:31Z
rev: 16
account: claude-altay-ea-claude
effort: medium
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Hub dili kararı (plan/13 'Karar: hub dili', plan/tartisma/hub-hakem-karari.md): kâhin, dilden bağımsız kabul düzeneğidir ve iki hub'ı aynı testlerle ölçer. v2'nin hub'a soketten bağlanan bütün kara kutu testleri (en az 29 dosya) değiştirilmeden `--hub=node|rust` ile koşar. Kalan ~30 birim test Rust testine ya da altın dosyaya çevrilir (kripto: `remote-vectors.json`). Ekransız uçtan uca hat ve `v2-parity.yaml`'ın CLI sütunu kâhine kayıtlıdır. Alfa Node SEA hub ile çıkar; kâhin geçiş kriterinin ölçüsüdür. S5'in parçası, G0'ı bekletir (plan/00 §5).

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Deneme S5: uygulama paketinde Node hub ve Rust… (nbhdjh)
- Bunu bekleyenler: Test T-1.3: v2 hub ve oturum testleri faustian… (j66e58); Kapı G0: yapıma geç / geçme (pekyk9); Rust hub iskeleti ve paralel port (`hub-*` cra… (2mwct1); Kapı H: hub geçişi (Node SEA → Rust, tek sefer… (prjv9c)
- Dalga: 2 (P0) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Karar: hub dili' ve plan/tartisma/hub-hakem-karari.md (Tur 4g). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `oracle run --hub=node` v2'nin hub'a soketten bağlanan bütün kara kutu test dosyalarını (liste betikle çıkarılıyor, en az 29) değiştirmeden Node SEA hub'a karşı koşuyor ve yeşil (CI, 3 OS)
- [x] `--hub=rust` aynı testleri Rust hub ikilisine karşı koşuyor; geçmeyen testler hata değil 'iletimde' olarak tabloya yazılıyor (her gece)
- [ ] ~30 birim test Rust testine ya da altın dosyaya çevrildi; kripto vektörleri `remote-vectors.json`'dan iki tarafta aynı sonucu veriyor (test)
- [x] Ekransız uçtan uca hat (6nq8bx) ve `v2-parity.yaml` CLI sütunu kâhin kümesine kayıtlı; `oracle report --json` hub başına yüzde ve iletim tablosunu veriyor
- [x] Bir v2 testi değiştirilirse ya da karantinaya alınırsa kâhin kırmızı (değişmezlik denetimi) ## Bilinen açıklar - Yalnız Unix'te koşan testler: `tests/cannot_be_fooled.rs`, `tests/hub_options.rs`, `tests/scratch_home.rs`, `tests/launch_stub.rs`. Windows'ta her biri görünür bir `skipped_on_windows` testi koşar. Windows oracle işi kural 2'yi gerçek 29 dosyada kanıtlar; `NODE_OPTIONS` geçişi, geçici HOME ve başlatma taklidi Windows'ta ölçülmez. - Kutu 2 kaldırıldı: gece koşusu v3 dalından tetiklenemiyor; Rust şeridi v3 push/PR işi ve Rust hub yokken görünür biçimde atlanıyor. - Kutu 3 açık: 28 birim test dosyası 2mwct1'i bekliyor; kripto testleri hub kodunu değil RustCrypto'yu sınıyor. - devices-hub, SEA ikilisinin `hub.js` mtime damgasına bağlı (5xfp0y). - 6nq8bx'in koşucusu yok; macOS CI henüz koşmadı. - İlk `discover` koşusu, kural gelmeden önce gerçek HOME altında 83 dosyayla koştu; ondan beri `discover` koşulmadı.

29 Aralık P0 kapanış denetimi (g19yb1), koordinatör kararı: "her gece" yerine v3-heavy'nin saatlik koşusu kabul (224 geçti, 83 iletimde).

29 Aralık, koordinatör kararı (Uşak 93 ölçümü, run 52491532115, macos-15-intel): macOS x86_64'te `--hub=node` oracle 29 dosyanın 0'ı yeşil; SEA hub ikilisi JS koşmadan açılışta çöküyor (dyld: unsupported thread-local, larger than 4GB). Derleme adımları eksiksiz (remove-signature, postject, adhoc imza). Node macOS x64'te SEA'yı desteklemiyor (Node belgesi; nodejs/node#62893). macOS x86_64 P0 kapsamı dışı; Linux ve Windows sonuçları geçerli. Intel'de hub gerekirse yol SEA değil (paketli node + hub.js), P0 dışı tasarım kararı. arm64 karşılaştırması runner kapasitesi yüzünden koşmadı.
