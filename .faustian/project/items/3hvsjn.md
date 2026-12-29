---
id: 3hvsjn
parent: hexhor
order: "di"
title: "Ajan limit değiştirmek isterse sana sorulur"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/1133
created: 2026-12-28T15:17:40Z
updated: 2026-12-28T16:37:11Z
rev: 6
account: claude-retrocket
---
v3'te birleşti (#1128, #1131, #1133, #1134). Bir ajan kendi sohbetinden bir limiti değiştirebiliyor. Nötr bir limit (ör. yazı boyutu) ya da bir sınırı sıkılaştırmak hemen uygulanıyor; koruyucu ya da güvenlik limitini gevşetmek istediğinde ajanın sohbetinde sana bir kart çıkıyor ("İzin ver" / "Reddet"), 120 saniye cevap gelmezse reddediliyor. Her değişiklik ajanın sohbetine bir satır olarak düşüyor ve limit geçmişinde "ajan, kartla" ya da "ajan, kartsız" diye görünüyor. Dışarıdan bağlanan MCP istemcileri bunu yapamıyor. 

Kart Türkçe (#1136): kart artık "<ajan> koruyucu bir limiti değiştirmek istiyor: <limit>, <eski> → <yeni>. İzin verilsin mi?" diye soruyor; güvenlik limitinde sonuna "Bunu yalnız sen onaylayabilirsin." ekleniyor. Düğmeler "İzin Ver" / "Reddet". Cevapsız kapanan kart "Reddedildi (cevap gelmedi)", "Reddedildi (Faustian yeniden başladı)" ya da "İptal (sohbet kapatıldı)" diyor. Değerlerin birimleri (ör. messages/h) ve sohbetteki satır şimdilik İngilizce.

Sohbet satırı Türkçe (#1138): ajan bir limiti değiştirdiğinde sohbette "Bu sohbetin ajanı <limit> limitini değiştirdi: <eski> → <yeni>" satırı çıkıyor; sonundaki parantez neden hemen uygulandığını ya da kartta senin izin verdiğini söylüyor. Değerlerin birimleri şimdilik İngilizce.

Ajan kapatamaz (#1142): "push onayı" (git.pushNeedsApproval) ve "Docker silme onayı" (docker.destroyNeedsApproval) limitlerini bir ajan kapatamıyor; böyle bir istek sana kart açılmadan hemen reddediliyor ve hiçbir şey değişmiyor. Bunları yalnız sen Ayarlar'dan ya da komut satırından değiştirebilirsin. Ajan bunları yeniden açabilir (sıkılaştırma).

Değerler Türkçe (#1143): kartta ve sohbet satırında limit değerleri artık Türkçe yazılıyor, örneğin "sınır yok → 30 mesaj/sa", "%80, %95", "boyut 1024 KB, süre 14 gün", "başlangıç saat 9, bitiş saat 17".

#1146 (v3 1d5518e1): ajan git.pushNeedsApproval ya da docker.destroyNeedsApproval'ı gevşetmeye kalkınca sohbette Türkçe satır: "…açık → kapalı yapmak istedi: reddedildi, ajan bunu gevşetemez; yalnız sen Ayarlar'dan ya da CLI'dan değiştirebilirsin."
