---
id: gsf3xb
parent: sks0er
order: "zzzzzzzzzzzzzz"
title: "İşlem tablosunda olup hub'ın yanıtlamadığı beş işlem: item.claim, item.attach, review.submit, jobs.get, runs.wait (UnknownOp)"
status: done
flags: [p3, hub, sonnet]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/1292
created: 2026-12-31T13:30:00Z
updated: 2027-01-01T16:35:00Z
rev: 3
account: claude-ravenbord
---
#1283'ün (o29j8t D) tablo testinde görüldü: bu beş işlem schema/ops.json'da var, hub UnknownOp döndürüyor. Ya v2 eşiyle yazılmalı ya da tablodan çıkmalı (v2'de karşılığı var mı bakılacak).

- [x] Her biri için karar: v2 karşılığı ve kullanan (CLI, MCP, telefon, ekran) yazıldı; yazılacaklar yazıldı (test), gereksizler tablodan çıktı (schema --check, ops-parity)
