## 10. Sahibin kararları (sade Türkçe)

Tur 2'den kalan bütün açık sorular aşağıda tek bir listede. Her sorunun yanında önerdiğimiz yanıt var. ★ işaretli soruların G0'dan önce yanıtlanması gerekiyor. Önerilen yanıtı kabul etmek için "kabul" demeniz yeterli. Bu belgede verilen kararlar da (çıkış kodları, adlar, bütçe numaraları, snap) önerilen yanıtlar olarak bu listede yer alıyor.

**CLI (`faustian` komutu)**
1. ★ **Ajanların kod değişiklikleri (inceleme defteri) uygulamada değil, hub'da (`faustiand`) tutulsun mu?** → **Evet.** Böylece inceleme ve kabul uygulama kapalıyken de yapılabilir: CLI'den, telefondan ya da sunucudan. Hub'da tutulmazsa pencere olmadan inceleme yapılamaz. (11 S1, 04)
2. **Pencere olmadan çalışan sürüm (`faustian-server`) ne zaman herkese açılsın?** → **Tarball ve konteyner P2'de, Homebrew, apt ve winget P3'te.** (11 S2)
3. **Terminalden gelen ve kimsenin onaylayamadığı komutlar için ek bir onay ayarı (`faustian.cli.confirmControl`) olsun mu?** → **Evet. Varsayılanı "hiç sorma" olsun (v2 gibi); ortak makineler için belgelerde "her zaman sor" önerilsin.** (11 S3)
4. **CI için `--on-permission reject` olsun mu? Bilerek "hepsine izin ver" seçeneği olmasın mı?** → **Evet**, "hepsine izin ver" seçeneği olmasın. (11 S4)
5. **Başka bir bilgisayardaki Faustian'a doğrudan bağlanmanın tek yolu SSH mi olsun (CLI için yeni bir ağ kapısı açılmasın)?** → **Evet.** Eşleştirilmiş bilgisayarlarda `-m` bugünkü gibi çalışmaya devam eder. (11 S5)
6. **Komutlar isim–fiil düzeninde olsun mu (`faustian chat send`), v2'deki komutlar da kalıcı takma ad olarak kalsın mı?** → **Evet.** (11 S6)
7. **CLI ile MCP yardımcısı aynı program olsun mu (`faustian mcp` / `faustian-mcp`)?** → **Evet.** Bir derleme, bir imza ve disk alanı kazanılır. (11 S7)
8. **Terminalden bir ajanın tarayıcı sayfası sürülebilsin mi (`browser … --chat`)?** → **Evet**, demo ve testler için. Kartta "terminalden sürülüyor" yazar. (11 S8)
9. **CLI mesajları P3'ten itibaren Türkçe de olsun mu?** → **Evet.** JSON, hata kodları ve çıkış kodları çevrilmez. (11 S9)
10. **Kullanıcılar kendi CI senaryolarını yazabilsin diye sahte ajan dağıtılan sürümde de olsun mu?** → **3.0'da hayır**, yalnız test derlemelerinde olsun. (11 S10)
11. **Bütün komutlar için tek çıkış kodu tablosu (11 §4.4) kabul mü?** → **Evet**: 9 pencere yok, 10 sürüm uyuşmazlığı, 11 çakışma, 12 hesap limiti, 13 yeniden giriş gerekli, 124 zaman aşımı. (bu belge §1)
12. **Ajan değişikliklerinin komutları `faustian changes …` adıyla mı olsun?** v2'deki `faustian reject` komutu izin kartını reddediyor; o yüzden en üst düzeyde `accept` ve `reject` kullanılmaz. → **Evet.** (bu belge §2)

**Editör ve inceleme**
13. ★ **Yazma bütçesi (B4) üçe bölünsün mü?** İşlemci süresi ≤ 2 ms; 120 Hz ekranda ≤ 10 ms; 60 Hz ekranda ≤ 18,7 ms. → **Evet.** Bugünkü "≤ 10 ms" tanımını 60 Hz ekranda hiçbir uygulama tutturamaz. (04 S1)
14. **Yeni bütçelerden B22 (hepsini incele) ve B23 (ajanın yazdığı parçanın ekranda görünmesi) G2'de kesin kapı, B20, B21 ve B24 hedef olsun mu?** → **Evet.** (04 S2)
15. **Ajanlar inceleme kararı veremesin mi (yetki varsayılan olarak kapalı, istenirse sohbet başına açılsın)?** → **Evet.** (04 S3)
16. **Kimin yaptığı bilinmeyen dış değişiklikler (biçimlendirici, git, başka bir editör) kendiliğinden kabul edilip yalnız kaydedilsin mi?** → **Evet**; bunları incelemek isteyen için bir ayar olsun. (04 S4)
17. **Kararı verilmiş değişiklik kümeleri 14 gün saklansın, defter en çok 1 GB olsun, bekleyenler hiç kendiliğinden silinmesin mi?** → **Evet.** (04 S6)
18. **Bir parça reddedilince ajana varsayılan olarak haber verilsin mi (turu bitince kuyruğa giren bir mesajla)?** → **Evet**, kapatmak isteyen için bir ayar olsun. (04 S7)
19. **8–50 MB arası dosyalarda yalnız ekrandaki kısım renklendirilsin mi (bütün dosyanın ana hattı ve katlaması olmadan)?** → **Evet**; sınırı S4'ün ölçtüğü bellek rakamları belirler. (04 S8)
20. **`faustian changes record` (CI'daki ya da Faustian dışındaki araçların değişiklikleri de incelemeye düşsün) ilk sürümde mi gelsin?** → **Evet, M1'de.** Yaklaşık 4 gün sürer. (04 S9)

**Hub, oturumlar ve terminaller**
21. **Çalışan bir tur varken güncelleme gelirse ne olsun?** → **Tur bitene kadar beklensin**, kullanıcıya bir de "Şimdi güncelle" düğmesi sunulsun. (05 S1)
22. **`faustiand` bilgisayar açılınca başlasın mı (telefon ve bildirimler uygulama kapalıyken de çalışsın diye)?** → **Evet, ama isteğe bağlı olsun**: Telefon ayarlarında bir düğme, varsayılanı kapalı. CLI'de karşılığı `faustian daemon service install`. (05 S2)
23. **Telefonlar için barındırılan bir aktarma sunucusu 3.0'da olsun mu?** → **Hayır, 3.0'dan sonra.** Şimdilik yerel ağ ve Cloudflare yeterli. (05 S3)
24. **MCP-over-ACP henüz bir taslak; ajan destekliyorsa kullanılsın, desteklemiyorsa HTTP'ye mi düşülsün?** → **Evet**, bir özellik bayrağının arkasında. (05 S4)
25. **Aynı araçta hesap değiştirmek için oturum dosyası hesaplar arasında kopyalansın mı, yoksa yalnız devir (özet ya da transkript) mi kullanılsın?** → **Yalnız devir.** Dosya kopyalamak belgelenmemiş bir yol ve kolay bozulur. (05 S5)
26. **Telefonda ve diğer bilgisayarlarda terminal olsun mu?** → **P3'te yetkiyle salt okunur görüntüleme olsun, yazma 3.0'dan sonra gelsin.** Bu, tur 1'deki "3.0'da yok" yanıtını değiştiriyor; terminaller artık hub'da. (05 S6)
27. **Hesap limiti sıfırlanınca kuyrukta mesajı olan sohbetler kendiliğinden yeniden denensin mi?** → **Evet**; yeniden deneme olunca bir bildirim gösterilsin. (05 S7)
28. **Sohbetlerin bir kopyası (araç çıktıları dahil) diskte, `~/.faustian` altında tutulsun mu?** → **Evet.** Dosyaları yalnız siz okuyabilirsiniz; sohbet silinince onlar da silinir. Kapalı sohbetler varsayılan olarak 30 gün tutulur, bu süre ayardan değişir. (05 S8)

**Arayüz**
29. ★ **Görünen her sohbet bölmesi kendi web görünümünde açılsın mı (en çok 6), tek ortak görünüm yerine?** Ölçüm: macOS'ta sohbet başına yaklaşık 13 MB daha fazla bellek. → **Evet.** Tasarımdaki ızgara bunu gerektiriyor ve kopyala/yapıştır sorununu çözüyor. Gerçek sohbet R-mac'te 35 MB'ı aşarsa yedek plan yerel sohbet görünümü. (03 S1)
30. **Linux'ta Wayland'de, adalar açıkken uygulama XWayland ile mi çalışsın (v3.0 için)?** → **Evet.** Wayland'e özgü yol (WPE) G0'da S1'in sonucuna göre kararlaştırılır. (03 S2)
31. **En düşük macOS sürümü ne olsun?** → **macOS 13.** macOS 13'te önizleme için ayrı tek bir varsayılan depo kullanılır. (03 S3)
32. **⌘K komut paleti olsun, VS Code'un ⌘K ile başlayan kısayolları da boş paletten tamamlansın mı?** → **Evet.** (03 S4)
33. **Ajanlar (MCP üzerinden) arayüzün ekran görüntüsünü alabilsin ya da arayüz ağacını okuyabilsin mi?** → **Varsayılan olarak hayır**; sohbet başına yetki verilerek açılabilsin. (03 S5)
34. **Diğer bilgisayarlara arayüz yetkisi (`ui`) varsayılan olarak kapalı olsun, her eş için ayrıca açılsın mı?** → **Evet.** (03 S6)
35. **Sohbet yazma kutusu v3.0'da yerel mi olsun?** → **Hayır.** Yalnız S1/S3'teki IME ve pano testleri başarısız olursa yerel yapılsın. (03 S7)
36. **MPL-2.0 lisanslı crate'ler (örneğin palet için `nucleo-matcher`) izin listesine girsin mi?** → **Evet.** MPL yalnız dosya düzeyinde etkili ve MIT ürüne uyuyor; `cargo-deny` listesine yazılsın. (03 S8)

**Yayın, güncelleme ve taşıma**
37. ★ **Sürüm derlemeleri için ayrı bir Apple silikon Mac mini alınsın mı (ölçüm makinesi R-mac'ten ayrı)?** → **Evet, P0'da alınsın.** GitHub'ın Intel Mac makineleri 2027'de kalkıyor ve arm64 kuyruğu saatlerce bekletebiliyor. Kiralık bulut Mac de fiyatlanabilir. (08 S1)
38. **Delta güncellemeler (yalnız değişen parçaları indirmek) P1'de mi gelsin?** → **Evet, P1'de.** İndirmeyi tam boyutun %12–40'ına düşürüyor; yavaş bağlantıda 11 dakika beklemiştiniz. Takvim sıkışırsa 3.0 sonrasına bırakılabilir. (08 S2)
39. **Güncelleme dosyaları yalnız GitHub'da mı dursun?** → **Evet.** Ama dosya biçiminde ikinci bir sunucu (ayna) için yer hazır olsun. (08 S3)
40. **Çevrimdışı kök anahtar nasıl saklansın?** → **Sizde duran bir donanım anahtarında, ayrıca güvenli bir yerde kâğıt yedekle.** (08 S4)
41. **Çökme raporları Sentry'ye gitsin mi (yığın izlerini üçüncü bir taraf görür)?** → **Evet.** Bellek dökümü (minidump) yalnız her rapor için ayrıca onay verilince gider. Raporlar temizlenir: ev klasörü, jetonlar ve sohbet metni çıkarılır. (08 S5)
42. **Linux'ta beta boyunca ayrı bir `faustian-preview` snap'i olsun mu, yoksa P4'e kadar yalnız tarball mı?** → **P4'e kadar yalnız tarball** (P3'ten itibaren deb de var). Snap CI'da derlenip denenir, P4'te v2'nin `faustian` snap adıyla yayımlanır. (08 S6; bu belge §5)
43. **Sunucular ve CI için `install.sh | sh` resmi kurulum yolu olsun mu?** → **Evet**, imza denetimiyle. (08 S7)
44. ★ **Takvim ve ekip:** tur 2'deki ayrıntıyla emek yaklaşık 65 kişi-aya çıkıyor. Bu, 3 mühendisle yaklaşık 21–22 ay, 4 mühendisle yaklaşık 17 ay demek. Ne yapalım? → **P1'den itibaren 4. bir mühendis alalım; CLI ve hub istemcisi akışının sahibi olsun.** Ayrıca **B19 (CLI) ve B27 (telefonda büyük sohbetin ilk ekranı ≤ 1 sn)** G2'de kesin kapı olsun. Daha hızlı bitirmek istersek yol kapsamı küçültmek (bu belge §8). (bu belge §7–8)
45. **Windows zip sürümü "ileri düzey" diye işaretlensin ve kullanıcılar Store'a yönlendirilsin mi? S9 iyi sonuç verirse (A) Store'da Windows 10 geri gelsin mi?** → **İkisine de evet.** Bir de, v2 güncelleyicisine ilerleme çubuğu ve kaldığı yerden sürme (V2G-5) **v3'ü beklemeden, şimdi** yapılsın mı? → **Evet.** Bu, v2'ye yapılacak küçük bir düzeltme. (08 S8, S9; bu belge R2-7)

---

