---
id: w0mzyq
parent: 37fmyg
order: zzyn
title: "Kâhin düzeneği: v2 kara kutu hub testleri değiştirilmeden `--hub=node|rust`"
status: toReview
flags: [p0, hub, opus, test]
blockedBy: [nbhdjh]
createdBy: agent Planlayıcı
owner: agent Sinsi Tahsin
created: 2026-12-24T11:49:04Z
updated: 2026-12-24T19:02:36Z
rev: 5
account: claude-altay-ea-claude
effort: medium
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
pr: https://github.com/denizgolbas/faustian/pull/132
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
- [x] Bir v2 testi değiştirilirse ya da karantinaya alınırsa kâhin kırmızı (değişmezlik denetimi)
