---
id: lc6y6p
parent: sks0er
order: "zzzzzzzzzzs"
title: "Windows, ara sıra: Japonca okumayla Enter'dan sonra yazma kutusuna eski metin geri geliyor (WebView2 insertText)"
status: accepted
flags: [p2, ui, opus]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T16:50:14Z
updated: 2026-12-31T01:00:00Z
rev: 3
account: claude-ravenbord
pr: 1271
---
y78ybh D2'de (2mwct1, 30 Ara) görüldü: Windows IME koşusu 52776273157'de composer "ja return" hücresi bir kez kırmızı. Kutu gönderilip boşaldıktan sonra WebView2 bir insertText "きます。" daha gönderdi; sonraki üç koşuda çıkmadı. Kullanıcıya görünür olabilir: gönderdikten sonra kutuda metnin bir parçası yeniden belirir. Sınıf belli değil (WebView2/TSF ya da composer'ın gönderim sırasında composition'ı kapatma sırası).

- [x] Neden bulundu (composer gönderimde açık composition'ı nasıl bitiriyor; TSF'nin geç commit'i); sınıflandı, kanıtla
- [x] Uygulamaysa düzeltildi: gönderimden sonra gelen geç insertText kutuya yazılmıyor ya da composition gönderimden önce bitiyor (Windows'ta tekrarlanan koşuyla, önce kırmızı)
