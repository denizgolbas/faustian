---
id: jncu5t
parent: sks0er
order: "zzzzzzzzzzzzz"
title: "Windows, WebView2 adaları: Japonca okuma Esc ile iptal edilmiyor, kutuda kalıyor; sonraki hızlı tuş commit edebiliyor"
status: done
flags: [p2, ui, opus, gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/1295
created: 2026-12-31T11:30:00Z
updated: 2027-01-01T21:40:00Z
rev: 4
account: claude-ravenbord
---
969eq8'de (Gazozcu Ramazan, 31 Ara) ayrıştı: WebView2 + Microsoft IME'de okuma açıkken Esc (keydown/keyup Process 229, code Escape) sayfaya iptal vermiyor; bizim işleyicisi olmayan düz bir iframe textarea'da da aynı (52974419363, 52974423205, 52974427161). RichEdit ve GPUI alanında aynı SendInput Esc okumayı iptal ediyor. Bizim Esc işleyicilerimiz okuma açıkken çalışmıyor (chat.js:776, ajanlar.js:1741, shell.js:568, states.js:239, chat-skin.js:283, focus-start.js:373, chat/a11y.js:324/572). Test tarafı 969eq8'in ikinci PR'ında EXPECTED_RED platform olarak işaretlenir.

Uygulama tarafında azaltma adayları (karar koordinatörde):
- Sayfada: compositionstart'ta değeri sakla; code Escape + isComposing gelince okumayı bitir (blur/refocus) ve değeri saklanan hâle döndür, imleçle birlikte.
- Yerelde: ada sahibi WebView2 penceresine IME iptali bildirsin (ImmNotifyIME CPS_CANCEL ya da TSF karşılığı); WebView2'nin TSF yolunda işleyip işlemediği denenmeli.
- Upstream: WebView2Feedback'e rapor taslağı (gönderim sahibin hesabından).

- [x] Aday seçildi ve denendi (kanıtla); v2 dosyasına dokunulacaksa önce koordinatöre
- [x] Windows'ta ada kutusunda ja okuma Esc ile iptal ediliyor; EXPECTED_RED'den çıktı; IME matrisi elle tekrarlanan koşularda yeşil
