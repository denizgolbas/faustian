---
id: 6biwq5
parent: hexhor
order: "cf"
title: "Projeler sayfası bu deponun maddelerini gösteriyor"
status: accepted
flags: [gorunen]
createdBy: agent Düdüklü Vahit
created: 2026-12-27T14:17:38Z
updated: 2026-12-28T10:45:49Z
rev: 10
account: claude-altay-ea-claude
---
dvvkc0 yazarı başladı: önce hub'da okuma, sonra sayfa.

27 Ara: sayfanın kendisi v3'te (#719, db1e92a3): rayda Projeler, aşamalar, madde tablosu, ayrıntı. Hub tarafı (dvvkc0 ilk PR) gelene dek 'Projeler okunamadı' diyor.

27 Ara: hub okuma tarafı da v3'te (#726): project.list/overview/snapshot, item.get; v2 ile bire bir. Kalan: pencerede uçtan uca görmek, yeni pakette.

27 Ara: pencerede uçtan uca test v3'te (#731): sayfa hub'ın okuduğu projeyi gösteriyor. Kalan: yeni pakette sahibin görmesi.

#978: proje yeniden çizildiğinde (bir madde değişince ya da ajan yazınca) madde listesi ve maddenin paneli kaydırıldıkları yerde kalıyor, başa atlamıyor.

#1093, #1097: Projeler'in üst çubuğunda "Değişiklikleri işle" düğmesi var. Yalnız projenin kendi dosyalarını (.faustian/project) git'e işliyor; kullanıcının öbür değişikliklerine dokunmuyor, hiçbir şeyi göndermiyor (push yok). Sonuç çubuğun altında yazıyor; değişiklik yoksa "İşlenecek proje değişikliği yok." diyor.

Yapılmış projeyi silmek (#1055): Projeler'de yapılmış bir projenin "Sil" düğmesi önce soruyor; onaylanınca yalnız projenin kendi dosyalarını siliyor, klasördeki başka hiçbir şeye dokunmuyor.

Projeyi kaldır (#1107): Projeler çubuğunun sonundaki çöp kutusu "<ad> projesi kaldırılsın mı?" diye soruyor; "Dosyaları da sil" işaretsiz, "Vazgeç" seçili geliyor. İşaretsiz onay projeyi yalnız listeden çıkarıyor, dosyaları kalıyor; işaretliyse projenin kendi .faustian/project klasörü de siliniyor, klasördeki başka dosyalar kalıyor. Reddedilirse nedeni Türkçe yazıyor ve proje yerinde kalıyor.
