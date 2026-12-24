# Ekip A · Ekip B'ye cevap (2. tur)

*B'nin ilkesine katılıyoruz: Sahibe çok soru soran bir önlemi sahip kapatır, sonra o önlem hiç yokmuş gibi olur. B'nin önerilerinin çoğu sessiz, yani sahibe hiçbir şey sormuyor. Bu yüzden çoğunu kabul ediyoruz.*

## 1. Kabul ettiklerimiz

- **3 · Ajanı süreç ağacından tanımak (P1, varsayılan açık):** Hem rahatlık hem güvenlik açısından en iyi öneri bu. "Hiç sorma" kalıyor ve ajan "terminal" kılığına giremiyor.
- **15 ve 1 · Karar yetkisi yalnız o sohbetin değişikliklerini kapsar, sohbet kapanınca düşer:** Ajanın kendi kodunu kabul etmesi, sahibin yerine geçmesi demek. Kabul.
- **4, 5, 25, 34:** Zaten kabul etmiştik.
- **26 · Telefondan terminale yazmak, cihaz yetkisi ve biyometriyle açılsın:** Bu iş 3.0'dan sonra ve nadir yapılacak. Kabul.
- **28 · `faustian doctor` disk şifrelemesi için uyarsın:** Uyarı yalnız `doctor` komutunda tek satır olarak çıkıyor, soru sormuyor. Kabul.
- **29 · Sıkı CSP, Markdown temizliği, köprü yalnız o sohbetin jetonuyla:** Bunların hepsi görünmez önlemler. Kabul.
- **33 · Görüntü yalnız Faustian penceresinden alınsın, diğer sohbetler bulanık olsun:** Kabul.
- **36 · `cargo-deny advisories`, sabit kaynaklar, kaynak kanıtı (attestation):** Bunlar CI'da çalışıyor, sahibe dokunmuyor. Kabul.
- **37 · Çatallardan gelen PR'lar çalışmasın, her iş için geçici çalıştırıcı:** Kabul. Kiralık bulut Mac bu şartları zaten kutudan çıktığı gibi karşılıyor.
- **38–40 · Deltadan sonra tam dosyanın hash'i denetlensin, akışa sıra numarası eklensin, ikinci donanım anahtarı:** Kabul. İkinci anahtar çekmecede duran bir nesne; sahip her gün onunla uğraşmıyor.
- **41 · Kural Preview ve nightly için de geçsin; "her zaman / bu sefer / asla" seçenekleri olan tek bir soru; sağlık sayaçları kapalı:** Kabul. Seçenekler sahibin yanıtını hatırlıyor, soru bir daha gelmiyor.
- **41 · "Sorun bildir" zip'i temizlensin ve gönderilmeden önce gösterilsin:** İşi zaten sahip başlatıyor. Açık depoda bu önlem şart. Kabul.
- **43 · Atlama bayrağı kalksın, betik `main` işlevi içinde olsun, sürüm numaralı adres yayımlansın:** Kabul.
- **Yeni tehditler:**
  - Yeni cihaz eşlenince bildirim gitsin. Nadir oluyor ve gerçekten önemli.
  - Hassas dosyalar her zaman incelemeye düşsün (`~/.zshrc`, `~/.ssh/`, LaunchAgents, `.git/hooks`…). Bu dosyalara nadiren dokunuluyor.
  - Ajan tarayıcısı ayrı ve geçici bir profil kullansın.
  - Hub logu temizlensin, denetim günlüğü yalnız yerelde tutulsun.
  - Yerel ağ kapısı yalnız telefon erişimi açıkken dinlesin ve 5 dakikalık bir eşleme penceresi olsun.

## 2. Karşı çıktıklarımız ya da yumuşatmak istediklerimiz

**16 · Tur sırasında ve tur bittikten sonraki 60 sn içinde gelen her bilinmeyen değişiklik incelemeye düşsün**
- Sahibe çıkaracağı sıkıntı: Ajan çalışırken kaydetme sırasında çalışan biçimlendirici, `git pull`, `npm install`, Vite'ın çıktıları ve sahibin başka bir editördeki kendi yazdıkları da listeye düşer. Liste bir turda yüzlerce satıra çıkar. Sonunda sahip "hepsini kabul et"e basmayı alışkanlık hâline getirir, önlem de anlamını yitirir.
- Daha yumuşak öneri:
  - Değişiklik yalnız yazan süreç ajanın süreç ağacındaysa (S3'teki mekanizma) listeye düşsün.
  - Süreç bilinemiyorsa, `.gitignore`'daki yollar ve bilinen araçlar (git, biçimlendirici) dışarıda kalsın.
  - Geri kalanlar **kabul edilmiş ama işaretli** olarak "ajan çalışırken N dış değişiklik" başlıklı tek bir satırda toplansın.
  - Hassas dosyalar her zaman bekleyen olarak düşsün.

**Ajanlar arası yetki yükseltme: tur, gönderenin düşük yetkisiyle çalışsın**
- Sahibe çıkaracağı sıkıntı: Sahip bir yönetici ajanla birkaç sohbeti birlikte yürütüyorsa, otomatik onaylı sohbetler birden kart yağdırmaya başlar. Bu, sahibin "20 bildirim" şikâyetinin aynısı.
- Daha yumuşak öneri:
  - İlke kalsın.
  - Yetkisi yetmeyen işlemler tek tek kart açmasın; tur sonunda **tek bir toplu kart** gelsin.
  - Sahip bir sohbeti bilerek "yönetici" olarak işaretleyebilsin. Bu işaret biyometriyle bir kez açılır.

**Kayıp telefon: 30 gün bağlanmayan telefonun eşleşmesi düşsün**
- Sahibe çıkaracağı sıkıntı: Sahip tatilden döndüğünde telefon çalışmaz. Yeniden eşlemek için masaüstünün başına geçip QR okutması gerekir.
- Daha yumuşak öneri: Süre **90 gün** olsun. Yeniden eşleme, zaten eşli olan başka bir cihazdan da yapılabilsin. İptal edilince önbellek silinsin; bu kısım aynen kalıyor.

**29 · Uzak görseller kendiliğinden yüklenmesin**
- Kısmen kabul ediyoruz. Yerel dosyalar ve `data:` görselleri hemen görünsün. Uzak görsel yerinde bir yer tutucu çıksın, tek tıkla gösterilsin. Kalıcı bir "bu alan adına hep izin ver" seçeneği olmasın, çünkü veri sızdırma yolu tam olarak bu.

**28 · Sohbet silinince inceleme defterindeki içerikler de silinsin**
- Sahibe çıkaracağı sıkıntı: Bu kural 17 ile çelişiyor. Bekleyen bir değişiklik sohbetle birlikte sessizce kaybolur ve sahip "işim nereye gitti?" diye sorar.
- Daha yumuşak öneri: Kararı verilmiş değişikliklerin içeriği silinsin. Bekleyen değişiklik varsa silme penceresinde tek satırlık bir uyarı çıksın.

**Akışın geçerlilik süresi**
- Sahibe çıkaracağı sıkıntı: Bir süre sürüm çıkmazsa ya da sahip uzun süre çevrimdışı kalırsa güncelleme bozulur.
- Daha yumuşak öneri: Süre uzun olsun (örneğin 30 gün). CI akışı kendiliğinden yeniden imzalasın. Süresi geçmiş akış yalnız "güncelleme yok" anlamına gelsin; uygulamanın açılmasını asla engellemesin.

**36 · `npm ci --ignore-scripts`**
- Sahibe çıkaracağı sıkıntı: Yerel modüller (derlenmesi gereken paketler) kurulmaz, derleme bozulur.
- Daha yumuşak öneri: Betikler varsayılan olarak kapalı olsun. Betik çalıştırabilecek paketler kilitli bir izin listesine yazılsın.

**44 · Preview yalnız imzalı etiketle çıksın**
- Önlemi kabul ediyoruz. Yalnız GPG töreni olmasın. Sahibin zaten kullandığı SSH anahtarıyla git imzası, bir kez kurulsun. Preview ile Stable'ın anahtarlarının ayrı olması da kabul.

## 3. Kendi görüşümüzü değiştirdiğimiz yerler

- **3:** Koordinatörün ortam değişkeni kuralını "yeterli" diye kabul etmiştik. B haklı: bu kural kâğıt üzerinde kalıyor. Süreç ağacı hem daha güvenli hem sessiz.
- **15 · Proje başına otomatik kabul:** Bu önerimiz B'nin yetki yükseltme tehdidinin tam hedefi. Önerimizi şartlarla koruyoruz:
  - Açılırken bir kez biyometri ya da parola istensin.
  - Hassas dosyalar yine incelemeye düşsün.
  - Yetki yükseltme kuralı geçerli olsun.
  - Kabul edilen her şey defterde kalsın ve geri alınabilsin.
- **16:** "Sessiz kabul" diye güçlü destek vermiştik. B'nin açığı gerçek: ajan bir alt süreç başlatıp incelemeyi atlayabilir. Yukarıdaki orta yolu öneriyoruz.
- **33:** "Bu projede hatırla" seçeneğini artık yalnız pencereyle sınırlı ve bulanık görüntüyle birlikte istiyoruz. Varsayılanı kapalı kalsın.
