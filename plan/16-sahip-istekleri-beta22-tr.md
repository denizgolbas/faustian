# 16 · Sahibin v2 beta.22 sırasındaki istekleri (v3'e de geçerli)

*24 Aralık 2026. v2'de beta.22 için yapılıyor; v3'te baştan böyle tasarlanacak. Projedeki taslak maddeler: "Sohbet · …", "Ajan · …", "Test · …".*

## Sohbet listesi ve durumlar
- **Sol listede yalnız sahibin sohbetleri.** Ajanların açtığı sohbetler, onları açan sohbetin altında kapalı durur ("2 alt ajan"). Senden bir şey bekleyen alt sohbet (izin, soru, hata) gizlenmez; ana sohbette ve zilde işaret çıkar. Hepsini düz görmek için bir ayar (varsayılan kapalı). `list_chats` ağacı ajanlara da gösterir.
- **Devirden sonra eski sohbet kendiliğinden kapanır.** Yeni sohbet sorunsuz açılınca; bekleyen izin/soru ya da süren tur varsa o bitince. Kayıt silinmez, yeni sohbetin başında "devralınan sohbet" bağlantısı olur.
- **"Bitti" yalnız gerçekten bitince.** Durumlar:
  - *Alt işler yürütülüyor*: kendi turu bitti, başlattığı ajanlar sürüyor (sayısıyla).
  - *Yarım kaldı*: uygulama kapandı/çöktü, ajan öldü, iptal, ağ/API hatası. Yeniden açılışta da böyle görünür. "Devam et".
  - *Limit doldu*: hesabın limiti bitti, açılış saatiyle ("07:00'de açılır"). "Başka hesapla devam et" (devir).
  - *Bitti*: normal bitti ve altında çalışan yok.
  Bildirimler, ses ve sesli mod aynı dili kullanır; alt işler bitmeden "bitti" bildirimi gelmez.

## Ajanlar ve hesaplar
- **Ajan başlatırken model, efor ve kip seçilir** (`start_agent` ve CLI), ilk tur o modelle çalışır; açık sohbetin modeli de değiştirilebilir. Hesap başına varsayılan model.
- **DeepSeek her zaman DeepSeek modeliyle açılır.** Bakiye boşsa ücretsiz `deepseek-v4.1-flash-free`; başka bir ücretsiz modele (ör. Big Pickle) asla düşmez.
- **DeepSeek hesap eklemede kendi seçeneği.** Anahtar doğru sağlayıcıya yazılır, kaydederken denenir; geçersizse hesap "girişli" görünmez ve ne yapılacağı yazılır. Ücretsiz modeller için anahtar gerekmediği söylenir.
- **Yönlendirici araçlarda (OpenCode) modelin sahibinin logosu** görünür (DeepSeek, Claude, GPT…).
- Ajan işleri yalnız Retrocket WORK grubundaki Claude hesapları ve DeepSeek ücretsiz modeliyle (plan 15). Codex ve Antigravity kullanılmaz.

## Klavye ve pano
- **Cmd/Ctrl+Shift+P** kabukta komut çubuğunu açar (Kod'da editör/terminal odaktayken VS Code'un listesi).
- **Sohbette kopyala/kes/yapıştır/tümünü seç** her yerde çalışır: yazma kutusu, mesajlar, kod blokları, yan yana sohbetler, Kod'un dock'u; tarayıcıdan biçimli yazı düz yazı olarak yapışır.

## Ajanların test düzeni
- **Test uygulamaları sahibin önüne asla çıkmaz.** Pencereli uygulama (test Faustian'ı, Simulator.app) açılmaz; otomatik testler, HTML'i görünmez tarayıcıda çizmek, CLI ve headless simctl. Elle deneme gereken yerler PR'da liste olur, sahip müsaitken yapılır. v3'te testler baştan pencere açmadan koşacak şekilde kurulur (offscreen/headless GPUI kipi).
