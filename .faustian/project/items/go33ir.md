---
id: go33ir
parent: sks0er
order: "zzzzzzzzzu"
title: "Windows: hub programları v2 gibi bulur (WinGet Links, PATHEXT, tekrar eden PATH)"
status: accepted
flags: [p1, hub, sonnet]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-29T17:35:55Z
updated: 2026-12-30T11:29:19Z
rev: 3
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1244
---
2mwct1'in PR B'sinde (#1223) v2'nin platform birim testlerinden çıkan üç ayrılık; units.json'da "diverges" olarak duruyor:
1. Hub `%LOCALAPPDATA%\Microsoft\WinGet\Links` klasörüne bakmıyor; WinGet ile kurulmuş node ya da claude Windows'ta bulunmayabilir (kullanıcıya görünür).
2. PATH'te harf büyüklüğü farklı olarak iki kez geçen klasörü teke indirmiyor.
3. `which` PATHEXT'i okumuyor, yalnız .exe ve .cmd deniyor.

- [x] Üç davranış v2 gibi; units.json'daki üç satır "diverges"ten "same"e dönüyor (eski hâlde altın test düşüyor)
- [x] Windows CI'da WinGet Links'teki sahte bir programın bulunduğunu gösteren test
