# Ekip B'nin cevabı: Ekip A'nın rahatlık önerilerine

Sahip hem rahatlık hem güvenlik istedi. A'nın önerilerinin çoğu sessiz ve güvenli; bunlara katılıyoruz.
Karşı çıktığımız yerlerde de yeni bir onay sorusu önermiyoruz. Önerdiğimiz şey, sahibin hiç görmeyeceği bir sınır.

## 1. Kabul ettiklerimiz

- **27, başarılı yeniden deneme sessiz olsun:** Kabul. Kuyruktaki mesajı sahip kendisi yazdı; tekrar gönderilmesi yeni bir yetki değil. Başarısız denemeler için tek bir toplu bildirim yeterli.
- **21, tur bitince sessiz güncelleme ve rozet:** Kabul. Güvenlik imzalı akıştan geliyor, sahibin tıklamasından değil. Tek şartımız: ana sürüm değişikliği (2→3 gibi) yine onaysız kurulmasın. Bu planda zaten böyle; yılda bir kez sorulur.
- **38, delta GA'dan sonraya:** Kabul. Güncelleyicide daha az kod, daha az saldırı yüzeyi demek. "Delta sonrası tam hash denetimi" önerimiz delta gelene kadar beklesin.
- **37, önce kiralık ya da GitHub'ın arm64 Mac'leri:** Kabul, hatta daha güvenli buluyoruz. Bu makineler her iş için sıfırdan açılır ve iş bitince silinir. Depo P2'de herkese açılınca kendi makinemizde çalıştırıcı tutmak, savunmamız gereken bir risk olurdu. İmza malzemesi yine yalnız GitHub ortamlarında (environments) kalır.
- **20, `changes record` P3'e:** Kabul. Güvenlik açısından bir farkı yok.
- **44'teki kapsam kesintileri (WPE, Homebrew ve winget sonraya):** Kabul. Daha az dağıtım kanalı, daha az imza ve tedarik zinciri yüzeyi demek.
- **18, 22, 25, 29, 35, 6, 1, 17:** A ile aynı yerdeyiz. 29'da istediğimiz CSP, uzak görsel engeli ve dar köprü sahibe görünmez; rahatlığa dokunmaz.

## 2. Karşı çıktıklarımız ya da şart koştuklarımız

**15, proje başına "otomatik kabul" düğmesi:** Fikre karşı değiliz, şart koşuyoruz.
- Risk: Sahip düğmeyi bir kez açıp unutur. Bundan sonra ajanın `.git/hooks`, `~/.zshrc` ya da `.github/workflows` gibi dosyalara yaptığı değişiklikler de kimse görmeden kabul edilir. Ajan bu ayarı kendisi açabiliyorsa düğme ajana verilmiş bir yetkiye dönüşür.
- Daha az sürtünmeli çözüm: Düğme olsun, ama **hassas dosyalar her zaman bekleyen listede kalsın**. Ayarı yalnız sahip değiştirebilsin; ajanın "terminal kılığına" girip bu ayarı açması süreç ağacı denetimiyle engellensin. Düğme açıkken üst çubukta küçük bir "otomatik kabul açık" işareti dursun. Sahip için fark yok: kodun %99'u yine kendiliğinden kabul edilir.

**33, ekran görüntüsü izni "bu projede hatırla":** Şartla kabul.
- Risk: Kalıcı izin, o projede açılan her sohbete geçer. Bunlara web sayfası okuyup istem enjeksiyonuna uğrayan bir sohbet de dahil. Görüntüde başka sohbetlerin sırları da görünür ve bu görüntü sağlayıcıya gider.
- Daha az sürtünmeli çözüm: Hatırlansın. Ama görüntü yalnız Faustian penceresinden alınsın ve diğer sohbet bölmeleri bulanıklaştırılsın. Böylece kalıcı izin sahibe soru sormadan güvenli kalır.

**16, dış değişiklikler hep kendiliğinden kabul:** Yarı yolda buluşalım.
- Risk: Ajan işini bir alt sürece ya da arka plan betiğine yaptırırsa değişiklik "bilinmeyen" sayılır ve incelemeyi atlar.
- Daha az sürtünmeli çözüm: Biçimlendirici ve git ajan çalışmıyorken yine sessizce kabul edilsin. İncelemeye yalnız iki şey düşsün: **ajan turu sürerken** o klasörde olan bilinmeyen değişiklikler ve hassas dosyalar. Bunlar bildirim göndermez; yalnız listede görünürler. Proje otomatik kabuldaysa hassas dosyalar dışındakiler yine kendiliğinden kabul edilir.

**3, ajanı `FAUSTIAN_CHAT` ile tanımak:** Aslında çatışmıyoruz; A da "ajan sahibin yerine geçmemeli" diyor.
- Risk: Ortam değişkenini silen bir ajan, sahibin terminali gibi görünür ve kendi kartını onaylar.
- Çözüm: Süreç ağacı denetimi. Bu tamamen görünmezdir ve hiç soru sormaz. A'nın istediği "hiç sorma" varsayılanını da asıl bu korur.

## 3. Fikrimizi değiştirdiğimiz yerler

- **37:** Mac mini'yi şartlarla kabul etmiştik. Artık A'nın sırasını öneriyoruz: önce geçici bulut makineleri. Mac mini ileride gerekirse önceki şartlarımız geçerli olsun: çatallardan gelen PR'ları çalıştırmasın, yalnız etiketli sürüm işlerini çalıştırsın, FileVault açık olsun.
- **16:** "Tur bittikten sonraki 60 sn" önerimizden vazgeçiyoruz. Gereksiz gürültü yaratır. Sınır yalnız "tur sürerken" ve "hassas dosyalar" olsun.
- **Kayıp telefon, biyometri:** Biyometriyi yalnız telefondan terminale yazma için istiyoruz; bu da 3.0'dan sonra gelecek. Otomatik onayı ya da otomatik kipi telefondan açmak biyometri istemesin. Bunun yerine masaüstüne bir bildirim gitsin ve işlem denetim günlüğüne yazılsın. Sahip telefonu çok kullanıyor; orada sürtünme olmamalı.
- **Kullanılmayan telefonun düşmesi:** 30 gün yerine **90 gün**. Sahip arada bir kullandığı bir tableti sık sık yeniden eşlemek zorunda kalmasın.
- **41:** A da kabul ediyor. Tek soru, "her zaman / bu sefer / asla" seçenekleriyle, ve yanıt bir daha sorulmamak üzere hatırlanır. Bunun Preview ve nightly için de geçerli olması şartımızı koruyoruz.

## Özet

Ortak zemin: **sessiz varsayılanlar, toplu bildirimler, kalıcı izinler.**
Bizim tek ısrarımız şu üç sınırın kalıcı izinlerle aşılamaması:
1. Ajan sahip kılığına giremez (süreç ağacı).
2. Hassas dosyalar her zaman listede görünür.
3. Ekran görüntüsü yalnız Faustian penceresinden alınır.
