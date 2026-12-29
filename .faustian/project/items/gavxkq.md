---
id: gavxkq
parent: hexhor
order: "d6"
title: "Sohbete bırakılan dosya sohbet klasörüne kopyalanıyor"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/947
created: 2026-12-27T23:59:01Z
updated: 2026-12-28T02:39:40Z
rev: 2
account: claude-retrocket
---
v3'te birleşti (#947). Sohbete yapıştırılan ya da klasör dışından bırakılan dosya sohbet klasöründeki .faustian/attachments'a kopyalanıyor; git onu görmüyor. Mesajın altındaki çip kopyanın yolunu gösteriyor (@.faustian/attachments/…), ajan da bu yolu alıyor. Dosya 50 MB'ı geçerse "en çok 50 MB olabilir (ayar: chat.dropMax)" deniyor. Sohbet unutulunca yalnız onun kopyaları siliniyor.

#1031: macOS'ta bırakılan ya da yapıştırılan HEIC resim ajana gerçek JPEG olarak gidiyor. Windows ve Linux'ta, ya da çevrilemezse, dosya olarak gidiyor ve sohbette nedenini söyleyen Türkçe bir not çıkıyor.
