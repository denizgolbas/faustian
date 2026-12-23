---
id: egt6g1
parent: gwwwkc
order: t
title: "CLI çekirdeği: komut ağacı, çıktı katmanı, çıkış kodları ve altın test düzeneği"
status: todo
flags: [p1, cli]
blockedBy: [vbcdsh, pekyk9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
clap ile isim–fiil komut ağacı (v2 fiilleri kalıcı takma ad), genel bayraklar, `--json` zarfı (`v`, `type`, `ok`), JSONL akışlar, renk ve EPIPE kuralı; 11 §4.4 çıkış kodu tablosu tek bir `exit.rs` tablosunda. Sahte hub ile altın testler (trycmd + insta), her JSON çıktısı şemaya karşı doğrulanır.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **CLI-1.2** Komut ağacı, genel bayraklar, yardım, sürüm, çıkış kodları — M, P1; bağlı: CLI-1.1
- **CLI-1.3** Çıktı katmanı: tablo, renk, JSON zarfı, JSONL, `--fields`, EPIPE — S, P1; bağlı: CLI-1.2
- **CLI-1.19** Altın test düzeneği: sahte hub, trycmd, insta, şema doğrulama — M, P1; bağlı: CLI-1.3

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] CLI-1.2: The clap tree of §3 compiles with `debug_assert`. Every global flag and env var works. `help --json` emits the full tree. The exit table of §4.4 is unit-tested for every hub error code.
- [ ] CLI-1.3: Every document has `v`, `type` and `ok`; errors go to stdout with `--json`. `NO_COLOR` is respected. `faustian chat list | head -1` exits 0. The schema is generated with schemars and checked in.
- [ ] CLI-1.19: The fake hub replays recorded frames. ≥ 150 golden cases on PR fast (≤ 2 min). Every JSON output validates. Ops coverage test and `schema-compat` are in CI.
