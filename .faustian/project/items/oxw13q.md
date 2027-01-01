---
id: oxw13q
parent: zy2eac
order: "zzzzznnnnnnn"
title: "Hesapları başka bilgisayara taşı: tek onayla, tek tek giriş yapmadan"
status: todo
flags: [p2, guvenlik, opus]
blockedBy: [53q4cd, 2fv6gv]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T09:34:20Z
updated: 2026-12-30T09:34:20Z
rev: 1
account: claude-ravenbord
---
Sahibin isteği (30 Aralık): "hangi bilgisayarda hangi hesaplar var görebildiğimiz yer… başka bilgisayara oturum aktarma… tek tek giriş yapılmaya uğraşılmasın". plan/13'teki dışa aktarma listesi ajan oturumlarını (`accounts/`) bilerek dışarıda bırakıyor; bu madde onu eşleşmiş bilgisayarlar arasında, şifreli bağlantı üstünden ve sahibin onayıyla açar.

Önce bir deneme gerekir: OAuth hesaplarında (Claude, Codex, Gemini) giriş bilgisini kopyalamak iki bilgisayarı da girişli tutuyor mu, yoksa yenileme anahtarı dönünce biri düşüyor mu. Düşüyorsa yol "uzaktan giriş" olur: yeni bilgisayar her hesabın girişini başlatır, giriş adresi ana penceredeki karta gelir, sahip zaten girişli tarayıcısında tek tıkla onaylar; şifre yazılmaz. API anahtarlı hesaplar (DeepSeek vb.) doğrudan kopyalanır.

- [ ] Deneme: her araç için kopyalanan giriş bilgisi iki bilgisayarda 48 saat boyunca geçerli kalıyor mu (yalnız test hesaplarıyla; sahibin gerçek ~/.faustian'ı ve Keychain'i kullanılmaz). Sonuç araç başına tablo.
- [ ] Bilgisayarlar sayfasında her bilgisayarın hesapları: ad, araç, girişli/çıkışlı, limit
- [ ] "Hesapları şuraya taşı": hedef bilgisayarı ve hesapları seç, tek onay kartı; kopyalanabilenler kopyalanır, kopyalanamayanlar için uzaktan giriş kartları sırayla gelir
- [ ] Taşıma yalnız eşleşmiş ve "Başlat" yetkisi olan bilgisayara, uçtan uca şifreli; giriş bilgisi log'a, olaya ve diske şifresiz girmiyor (test)
- [ ] Hedefte hesap klasörü 0700, giriş dosyası 0600; macOS'ta Keychain öğesi hedefin kendi Keychain'ine yazılıyor (test)
