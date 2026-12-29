---
id: egxc0f
parent: hexhor
order: "d2"
title: "Projeler'de ajanla planlama ve inceletme"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/924
created: 2026-12-27T23:18:31Z
updated: 2026-12-28T07:58:08Z
rev: 6
account: claude-retrocket
---
v3'te birleşti (#924, hub #904/#918). Projeler'de "Bir ajanla planla" / "Parçala" seçilen hesapla bir planlayıcı sohbeti başlatıyor; bitmiş maddede "Bir ajana incelet" başka bir hesapla gözden geçirici başlatıyor (kabul edebilsin mi, sorarak). Taslaklar "Planı kabul et" / "Taslakları sil" ile işleniyor.

#1072: planlayıcı ajanın cevabındaki iş listesi projeye taslak iş olarak ekleniyor (öncekinin yerine geçiyor). Sohbette "Projeye N taslak iş eklendi. Planı Projeler görünümünde kabul et." yazıyor. 50'den fazla iş için önce izin soruluyor.

#1077: "Taslakları sil" ve "Geri al" taslağın altına konmuş kullanıcı işini artık silmiyor; işi kalan en yakın üst işe taşıyor. Bu yüzden "Geri al" artık silme uyarısı sormuyor.

#1058: Windows'ta inceleme yorumu ajana tam yol değil dosya adıyla gidiyor ("topla.py:1 — …"), macOS'taki gibi.

#1091, #1092: maddenin "Ajan ayarları"nda "İnceleme modeli" ve "İnceleme hesabı" var. Maddenin kendi inceleme hesabı varsa "Bir ajana incelet" onu seçili olarak açıyor ve inceleyici o hesap ve modelle başlıyor. Yanlış bir ayar alanın altında Türkçe söyleniyor.
