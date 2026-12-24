# Ekip A · Rahatlık ve hız

*Kaynak: `12-kararlar-sorular-tr.md` (45 soru) ve `13-sahip-kararlari.md` (koordinatörün kararları).*
*Sahibin sözleri: "onay alma işi saçma", "20 tane bildirim geliyo… saçma".*
*Burada yalnız değiştirmek istediğimiz ya da özellikle desteklediğimiz sorular var. Güvenliğin açıkça ağır bastığı yerlerde geri adım attık; bunları "kabul" diye işaretledik.*

## Değiştirmek istediklerimiz

**15 · Ajanlar inceleme kararı veremesin**
- Şu anki karar: Yetki varsayılan olarak kapalı, istenirse sohbet başına açılır.
- Önerimiz: Ajanın kendi kararı kapalı kalsın. Ama sahibe **proje başına bir "otomatik kabul" düğmesi** verilsin. Açıkken ajanın değişiklikleri kendiliğinden kabul edilir, defterde kalır ve sonradan tek tıkla geri alınabilir.
- Neden: Kararı yine sahip verir, ajan sahibin yerine geçmez. Sahip her parçaya tek tek "kabul" demek zorunda kalmaz. Yetkiyi her yeni sohbette yeniden açmak da tam sahibin "saçma" dediği türden bir iş.

**27 · Hesap limiti sıfırlanınca sohbetler kendiliğinden yeniden denensin**
- Şu anki karar: Evet, her yeniden denemede bir bildirim gelir.
- Önerimiz: Yeniden deneme olsun, ama **bildirim gelmesin**. Sohbet listesinde küçük bir işaret yeterli. Bildirim yalnız deneme başarısız olursa gelsin, o da hepsi için tek bir bildirim olarak.
- Neden: 10 sohbet kuyrukta beklerken her deneme bildirim gönderirse sahibin şikâyet ettiği "20 bildirim" tam olarak bu olur. Her şey yolunda gidiyorsa sahibe haber vermeye gerek yok.

**21 · Tur sürerken güncelleme gelirse**
- Şu anki karar: Tur bitene kadar beklenir ve bir "Şimdi güncelle" düğmesi gösterilir.
- Önerimiz: Beklensin, tur bitince **sessizce** güncellensin. Düğme açılan bir pencerede değil, üst çubukta küçük bir rozet olarak dursun.
- Neden: Güncelleme sahipten bir karar istemiyor, kendisi yapılabilir. Açılan pencere ya da bildirim sahibe gereksiz yere bir iş daha çıkarır.

**38 · Fark indirme (delta) P1'de gelsin**
- Şu anki karar: Evet, P1'de gelsin.
- Önerimiz: **GA'dan sonraya** kalsın. P1'de yalnız kaldığı yerden devam ve ilerleme çubuğu olsun.
- Neden: Sahibi kızdıran şey 11 dakikalık belirsiz bekleyişti. İlerleme ve kaldığı yerden devam bunu büyük ölçüde çözüyor (v2'de #97 ile yapıldı bile). Delta, planın kendi listesinde de "kesilebilir" diye geçiyor ve haftalar kazandırır.

**37 · Sürüm derlemeleri için ayrı Mac mini**
- Şu anki karar: P0'da Mac mini ya da kiralık bulut Mac alınır.
- Önerimiz: **Önce kiralık bulut Mac ya da GitHub'ın arm64 makineleri** kullanılsın. Mac mini yalnız P0'daki kuyruk ölçümleri gerçekten kötü çıkarsa alınsın.
- Neden: Masada bir donanım daha demek kurulum, güncelleme ve elektrik demek. Ölçmeden donanım almak gereksiz bir tören.

**33 · Ajanlar arayüzün ekran görüntüsünü alabilsin mi**
- Şu anki karar: Varsayılan olarak kapalı, sohbet başına açılır.
- Önerimiz: Varsayılan kapalı kalsın. Ama verilen izin **"bu projede hatırla"** seçeneğiyle proje başına kalıcı olabilsin.
- Neden: Aynı projede her yeni sohbet için aynı izni yeniden vermek gereksiz bir onay. Varsayılanın kapalı kalması yeterli bir güvenlik, çünkü ekran görüntüsü ajanın sağlayıcısına gider.

**20 · `faustian changes record` M1'de gelsin**
- Şu anki karar: Evet, M1'de (yaklaşık 4 gün).
- Önerimiz: **P3'e kaysın.**
- Neden: Bu özellik CI ve dış araçlar için. Sahip v3'ü önce tek başına kullanacak, M1'de buna ihtiyacı yok. Kazanılan 4 gün, sahibin hemen hissedeceği bir işe harcanabilir.

## Güçlü desteklediklerimiz

- **3 · Terminal komutları için ek onay:** "Hiç sorma" varsayılanını destekliyoruz. Koordinatörün eki de doğru: `FAUSTIAN_CHAT` taşıyan ajan komutları ajan kurallarına uymalı. **Kabul:** Ajan sahibin yerine geçememeli.
- **16 · Dış değişiklikler kendiliğinden kabul edilsin:** Biçimlendiricinin ya da git'in her değişikliğini incelemeye düşürmek sahibe bir onay yağmuru demek. Kayıt tutmak yeterli.
- **18 · Ret, ajana kendiliğinden bildirilsin:** Sahip "neden reddettim" diye ayrıca yazmak zorunda kalmaz. İşi ajan kendisi toparlar.
- **22 · `faustiand` açılışta başlasın:** Koordinatörün çözümü iyi: telefon ilk eşlenince bir kez sorulur, sonra bir daha sorulmaz. Tek soru bu konudaki bütün bildirim sorununu çözüyor.
- **25 · Hesap değiştirirken yalnız devir:** Bozulabilen bir dosya kopyalama yerine her zaman çalışan devri seçiyoruz. Sahibin rahatı, ara sıra bozulan bir kolaylıktan önce gelir.
- **29 · Her sohbete ayrı web görünümü:** Kopyala/yapıştır sorununu çözüyor. Sohbet başına 13 MB, sahibin gündelik sıkıntısının yanında küçük bir bedel.
- **35 · Yerel yazma kutusu v3.0'da yok:** Hız için doğru. Bugünkü kutu çalışıyor; testler geçerse yerel kutuyla zaman kaybetmeye gerek yok.
- **44 · 4. mühendis ve B27 kesin kapı:** Daha hızlı teslim demek. B27 (telefonda büyük sohbet ≤ 1 sn) doğrudan sahibin rahatı, çünkü sahip telefonu çok kullanıyor. Ayrıca kapsam kesintilerini de öneriyoruz: WPE denemesi ertelensin, Homebrew ve winget 3.0'dan sonraya kalsın.
- **6 · v2 komutları takma ad olarak kalsın:** Sahibin alışkanlıkları bozulmaz.
- **1 · İnceleme defteri hub'da:** Sahip incelemeyi telefondan, pencere açmadan yapabilir.
- **17 · Bekleyen değişiklikler hiç kendiliğinden silinmesin:** "İşim nereye gitti?" sorusu hiç çıkmaz.

## Güvenliğe bıraktıklarımız (açıkça kabul)

- **4 · CI'da "hepsine izin ver" yok:** Bu kural CI içindir, sahibin gündelik işine dokunmuyor. Kabul.
- **5 · Uzak bağlantıda yalnız SSH:** Yeni bir ağ kapısı açmak sahibe bir rahatlık kazandırmaz, yalnız saldırı yüzeyini büyütür. Kabul.
- **26 · Telefonda terminal yalnız okunur:** Telefondan yazılan terminal, uzaktan açılmış bir kabuk demek. Bu konuda acele etmeyelim. Kabul.
- **34 · Diğer bilgisayarlara `ui` yetkisi kapalı:** Kabul.
- **40 · Kök anahtar donanım anahtarında, kâğıt yedekli:** Bu bir tören, ama yılda bir iki kez yapılıyor ve her sürümde sahibe dokunmuyor. İmza anahtarı çalınırsa bütün kullanıcılar tehlikeye girer. Kabul.
- **41 · Çökme raporları varsayılan kapalı, ilk çökmede bir kez sorulur:** Veri üçüncü bir tarafa gidiyor. Tek bir soru da kabul edilebilir bir bedel. Kabul.

## Bizim için en önemli 5 nokta

1. **Bildirim yalnız sahibin bir şey yapması gerektiğinde gelsin (27, 21).** Başarılı yeniden denemeler ve güncellemeler sessiz olsun. Bildirimler tek tek değil, toplu gelsin.
2. **Onaylar kalıcı olabilsin (15, 33).** "Bu projede hatırla" ve proje başına "otomatik kabul" olsun. Ajana sahip adına karar yetkisi verilmesin, kararı sahip versin.
3. **Daha hızlı teslim için kapsam kesilsin (38, 20, 44).** Delta GA'dan sonraya, `changes record` P3'e kalsın. WPE ertelensin, Homebrew ve winget 3.0'dan sonraya kalsın. 4. mühendis alınsın.
4. **Ölçmeden donanım alınmasın (37).** Önce kiralık Mac kullanılsın, Mac mini yalnız gerekirse alınsın.
5. **Bir kez sor, bir daha sorma (3, 22, 41).** "Hiç sorma" varsayılanı korunsun. Gereken sorular tek seferlik olsun ve verilen yanıt hatırlansın.
