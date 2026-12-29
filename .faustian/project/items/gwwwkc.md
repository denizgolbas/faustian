---
id: gwwwkc
parent: 60m8c6
order: g
title: "CLI · `faustian` komutu: her özellik komut satırından (birinci sınıf akış)"
status: running
flags: [cli]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-29T15:10:28Z
rev: 4
account: claude-ravenboard
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Sahibin isteği: "cliye çok önem ver". `faustian` komutu uygulama ve telefonla eşit bir istemcidir: her özellik CLI'den JSON çıktısıyla, sabit çıkış kodlarıyla ve pencere olmadan kullanılabilir; ajanlar, CI, sunucular ve diğer bilgisayarlar da kullanır. Kurallar: ops şemasındaki her işlemin bir CLI biçimi ya da yazılı gerekçesi var (CI denetler); CLI hub'ın işini yapmaz (adlar, yetkiler, onay kuralı hub'da); yeni bir işlem tek PR'da şema satırı + hub kodu + CLI komutu + altın test ile gelir; çıkış kodu tablosunun tek sahibi plan/11-cli-deep.md §4.4.

Bu akışın P0–P3 işleri bu maddenin altındadır. Her alt madde kendi aşama kapısını bekler ve kendi aşamasının kapısını tutar (bayraklar: p0…p3). Bazı CLI işleri başka akışların maddelerinde de var (protokol crate'leri, faustian-mcp, `faustian ui`, migrate komutları); onlar "cli" bayrağı taşır. P4'teki ad devri (`faustian`) "v2 kimliklerini devral" maddesinde. Tahmini emek: ~6–7 kişi-ay (plan/12 §8).

Kaynak: plan/12-round2-decisions.md §7; plan/11-cli-deep.md §1, §3–4. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Kapsayıcı: kendi işi yok, 14 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenboard` (Altay Gmail). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Her ops satırının `cli` bloğu var; `ops_coverage` testi CI'da yeşil
- [ ] Bütün v2 komutları takma ad olarak çalışıyor; v2 altın derlemi ve `cli.test.js` / `machines-cli.test.js` Rust ikiliye karşı geçiyor
- [ ] Başsız işlevsel hat (yalnız `faustiand`, pencere yok) üç işletim sisteminde her PR'da yeşil
- [ ] Tek çıkış kodu tablosu 11 §4.4; diğer belgeler ona işaret ediyor (plan/12 §1)
- [ ] B19 (CLI boyutu ve gecikmesi) G2'de tutuyor
