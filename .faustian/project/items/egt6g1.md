---
id: egt6g1
parent: gwwwkc
order: t
title: "CLI çekirdeği: komut ağacı, çıktı katmanı, çıkış kodları ve altın test düzeneği"
status: todo
flags: [p1, cli, opus]
blockedBy: [vmsjzd, pekyk9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:58:00Z
rev: 6
account: claude-ravenboard
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: M
tool: claude
---
clap ile isim–fiil komut ağacı (v2 fiilleri kalıcı takma ad), genel bayraklar, `--json` zarfı (`v`, `type`, `ok`), JSONL akışlar, renk ve EPIPE kuralı; 11 §4.4 çıkış kodu tablosu tek bir `exit.rs` tablosunda. Sahte hub ile altın testler (trycmd + insta), her JSON çıktısı şemaya karşı doğrulanır.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **CLI-1.2** Komut ağacı, genel bayraklar, yardım, sürüm, çıkış kodları — M, P1; bağlı: CLI-1.1
- **CLI-1.3** Çıktı katmanı: tablo, renk, JSON zarfı, JSONL, `--fields`, EPIPE — S, P1; bağlı: CLI-1.2
- **CLI-1.19** Altın test düzeneği: sahte hub, trycmd, insta, şema doğrulama — M, P1; bağlı: CLI-1.3

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — CLI çekirdek zinciri
- Önce bitmesi gerekenler: faustian-proto ve faustian-link crate'leri (un… (vmsjzd); Kapı G0: yapıma geç / geçme (pekyk9)
- Bunu bekleyenler: CLI uygulamayı açma, kabuk tamamlama, man sayf… (3j15ct); CLI dağıtımı ve olgunluk: Homebrew, winget, Tü… (5h9ca0); Taşıma güvencesi: iş taşıma, ek-yalnız kural d… (f49pby); Ses · Hub: dikkat durumu, bildirim yönlendiric… (ftzhrg) ve 7 madde daha
- Dalga: 12 (CLI) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~43 saat** (aralık 16–107 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.2: The clap tree of §3 compiles with `debug_assert`. Every global flag and env var works. `help --json` emits the full tree. The exit table of §4.4 is unit-tested for every hub error code.
- [ ] CLI-1.3: Every document has `v`, `type` and `ok`; errors go to stdout with `--json`. `NO_COLOR` is respected. `faustian chat list | head -1` exits 0. The schema is generated with schemars and checked in.
- [ ] CLI-1.19: The fake hub replays recorded frames. ≥ 150 golden cases on PR fast (≤ 2 min). Every JSON output validates. Ops coverage test and `schema-compat` are in CI.
