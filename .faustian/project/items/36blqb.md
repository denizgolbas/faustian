---
id: 36blqb
parent: p62aa8
order: "zc"
title: "Linux: panodaki resim composer'a ek olarak yapıştırılıyor"
status: accepted
flags: [p1, ui, opus]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-29T17:16:46Z
updated: 2026-12-30T10:49:34Z
rev: 3
account: claude-ravenbord
---
#1213'te görüldü, Linux X11. GTK panosu image/png sunuyor ama `paste` olayı sayfaya hiç tür ve dosya olmadan geliyor; WebKitGTK resmi vermiyor. Barındırıcı resmi panodan kendisi okuyup composer'a ek olarak vermeli.

- [x] Linux'ta panoda resim varken composer'a Ctrl+V resmi ek olarak alıyor (macOS/Windows'taki gibi), metin yapıştırma bozulmuyor
- [x] #1213'ün `EXPECTED_RED` tablosundaki composer image hücresi listeden çıkıyor ve yeşil
