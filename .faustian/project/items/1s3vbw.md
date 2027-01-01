---
id: 1s3vbw
parent: sks0er
order: "zzzzzzzzzzo"
title: "fifty testi Windows'ta satırın çizimini ölçmüyor: sözün zamanı köprünün aldığı anda tutulmalı"
status: accepted
flags: [p3, ui, sonnet]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T14:55:52Z
updated: 2026-12-30T16:23:38Z
rev: 2
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1259
---
#1257'nin kırmızı kanıtında (fpbz85 yazarı, 30 Ara) görüldü: chatRow'a ~20 ms meşgul döngü eklenince Linux ve macOS düştü, Windows düşmedi (min 5,8 ms; dispatch 52762390893). Windows'ta kabuk sözü testin eklediği dinleyiciden önce duyup çiziyor (testin kendi yorumu); ölçülen aralık çizimi içermiyor. #1257'den önce de vardı.

- [x] Windows'ta söz → satır aralığı çizimi içeriyor (sözün zamanı köprünün aldığı anda); aynı 20 ms meşgul döngüyle Windows da düşüyor (kırmızı kanıt)
