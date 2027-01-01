---
id: nqpfe4
parent: sks0er
order: "zzzzzzzzzv"
title: "Ada köprüsü: Windows ve macOS'ta clip.readFiles cevapsız kalmıyor, hemen ret dönüyor"
status: accepted
flags: [p3, ui, sonnet]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T12:03:13Z
updated: 2026-12-30T14:58:37Z
rev: 2
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1252
---
c98tv5'in Windows pano koşusunda (run 52742713101, y78ybh) görüldü: sayfanın `clip.readFiles` isteğine Windows'taki ev sahibi hiç cevap vermiyor, istek kendi süresi dolana kadar (20–30 sn) bekliyor. Ürünün sayfası bu isteği yalnız sys.init'in platformu "linux" iken gönderiyor (`chat-compat.js:59`), bu yüzden bugün kullanıcıya görünmüyor; ama `req: true` bir istek her işletim sisteminde cevap almalı.

- [x] Windows ve macOS ev sahibi `clip.readFiles`'a hemen bir ret döner (Linux'taki anahtarsız ret iletisiyle aynı biçimde); sayfa beklemez
- [x] Testte cevapsız kalan her `req: true` köprü isteği sayılıyor; Windows ve macOS'ta 0 (eski hâlde kırmızı)
