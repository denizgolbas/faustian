---
id: 1xgkza
parent: hexhor
order: "de"
title: "Maddenin ajanı işi bitirdiğini söyleyince madde incelemeye geçer"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/1059
created: 2026-12-28T04:23:01Z
updated: 2026-12-28T05:31:34Z
rev: 4
account: claude-retrocket
---
v3'te birleşti (#1059). Bir maddenin ajanı cevabını "ITEM: done: …" ile bitirince Projeler sayfasında madde "İncelemede" olur, sonucu maddenin "Result" bölümüne yazılır. Ayarlar'da "Biten maddenin sohbeti kapansın" açıksa sohbet kendiliğinden kapanır, kapalıysa açık kalır. Okunamayan ya da izin verilmeyen bir satır sohbette "İş: …" diye görünür. Ajanın sorusu (ITEM: ask) şimdilik yalnız maddenin günlüğüne yazılıyor, Pano'da görünmesi sonra gelecek.

#1064: İnceleme'de yeniden açılan iş, ajanı yorumu yanıtlayınca yeniden "ÇALIŞIYOR" diyor (v2'deki gibi).

#1065, #1066, #1067: ajanın sorusu (ITEM: ask) artık Bekleyenler'de "Bir soru soruyor" kartıyla görünüyor. Evet/Hayır ya da yazılan cevap ajanın sohbetine maddenin başlığıyla bir kez gidiyor. Boş cevap kabul edilmiyor, soru açık kalıyor. Soruyu yalnız kullanıcı cevaplayabiliyor.

#1071: inceleyen ajan işi geri gönderince (ITEM: verdict: reopen) madde geri açılıyor, inceleyenin sohbetinde "İnceleme uygulandı: Geri gönderildi." yazıyor ve yorum işçinin sohbetine "Review → <ad>" etiketiyle gidiyor. Kabul yetkisi olmayan inceleyenin kararı öneri olarak kaydediliyor.
