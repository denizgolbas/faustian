# T-0.1 raporu: test sürücüsü denemesi (yf99c9; UI-S1.10)

Bu dosya T-0.1'in özeti; ayrıntı ve yöntem: [`spikes/yf99c9/RAPOR.md`](../../spikes/yf99c9/RAPOR.md). Kod: `crates/t01-driver`. PR: #166.

## Sonuç

Bir GPUI penceresi ve web adası, cargo özelliği `automation` ile açılan bir sürücüyle testlerden sürülebiliyor: `query`, `click`, `type`, `key`, `wait_for`, `island.query/click/type/wait_for/eval`. Gerçek fare ya da klavye yok, hiçbir pencere öne gelmiyor: yerel girdi GPUI'nin `Window::dispatch_event` / `dispatch_keystroke` yolundan, ada çağrıları köprü v0 üzerinden gidiyor. Bir bekleyiş yalnız koşulunu değiştirebilecek şeyle uyanıyor (adındaki olay ya da çizilen kare); senaryo denetim sayısını ve adımdaki olay ve kare sayısını sınırlıyor.

- **Linux ve Windows: CI'da**, x64 ve arm64 (koşu 51816771947, baş a3d7245): 3 × 22/22, ret 5/5, öz sınama 16/16; yerel olay bekleyişi 2 denetim / 1 olay / 0 kare, `island.query` ortanca 0,56–0,97 ms. O koşunun kırmızısı denetimin kendi hatasıydı (Windows'ta `unused_mut`, işaret denetiminde tür adı arayan iki dize), sonraki başta düzeltildi.
- **macOS: yalnız yerel gizli koşu, CI yok.** 8d95ee0: 3 × 22/22, ret denetimleri 5/5, öz sınama 16/16, uygulama hiç öne gelmedi.
- Özelliksiz derlemede soket, komutlar, sayfa betiği, öğe kaydı, olay kaydı ve bekleme motoru yok (`ci/marker.sh`, 19 dize).
- Sürücü yalnız loopback'e bağlanır, koşucuyu tek kullanımlık bir belirteçle (yalnız sahibine okunur dosya, ortam değişkeni değil) doğrular, her ada çağrısına son tarih koyar, köprünün hız sınırına takılan yanıtları `rate_limited` hatası olarak bildirir.

## Sorunlar

1. GPUI 0.3.0'da öğe ağacına genel yol yok; her öğe sınırlarını bir `canvas` ile yazıyor. Üründe her denetim aynı `test_id` yardımcısından geçmeli.
2. Girdi `AsyncApp::update_window` ile verilmeli; `WindowHandle<V>::update` içinden verilirse görünüm kendini yeniden kiralar.
3. GPUI etkin olmayan pencerenin karelerini 33,3 ms'de bir kareyle sınırlar; gizli macOS penceresinde ertelenen kareyi kimse çizmez. Sürücü altında sınır kapalı. **UI kabuğu için:** gizli ya da hiç etkin olmamış ürün penceresinde de aynı erteleme var. **Ölçüm için:** sürücü altında ölçülen kare sayıları ve değişiklikten kareye süreler, etkin olmayan pencerede ürünün değil.
4. macOS'ta `island.query` ~25 ms: GPUI yazılan girdiden sonra 1 s boyunca her kareyi sunuyor; WebKit değil. Girdi yokken 1 ms altı.
5. Gizli adanın sayfası barındırıcıdan ileti gelmeyince birkaç saniyede duruyor (macOS); gizli adada sayfa saatine güvenilemez.
6. Sürücü betiği sayfanın kendi JS dünyasında: nonce yalnız körlemesine yanıtları reddediyor; ileti yolunu saran bir sayfa her `island.*` yanıtını değiştirebilir. **Ürünün sürücüsü için gereksinim:** betik yalıtılmış bir JS dünyasında çalışmalı (WKWebView içerik dünyası, WebView2/WebKitGTK karşılıkları); testler güvenmedikleri sayfayı sürmemeli.
7. `island.eval` CSP yüzünden `evaluate_script` ile giriyor; ada girdisi DOM düzeyinde (`isTrusted` false), IME ve odak geçişleri plan/10'un C takımına kalıyor.
8. Soket yerine loopback TCP (Rust std'de Windows için yerel soket/boru yok).
