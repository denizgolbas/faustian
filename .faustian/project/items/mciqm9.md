---
id: mciqm9
parent: sks0er
order: "zzzzzzzzzzm"
title: "Dar ray: sohbet satırının adı görünen metni içermiyor (WCAG 2.5.3, axe label-content-name-mismatch)"
status: accepted
flags: [p2, ui, sonnet]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T13:05:26Z
updated: 2026-12-30T17:25:30Z
rev: 2
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1260
---
98k3ly yazarı (30 Ara) buldu: 640 px'te dar rayda sohbet satırı `role=option`; görünen metni yalnız avatar harfleri ("S1"), adı "Sohbet 1, Henüz mesaj yok, Başlıyor, şimdi". Görünen metin adda geçmediği için sesle kumanda edenler ("S1'e tıkla") satırı bulamaz. design/'daki ince ray da aynı hatayı veriyor.

- [x] Dar rayda her sohbet satırının erişilebilir adı görünen metni içeriyor (ya da görünen harfler ad hesabının dışında ve kural ihlali yok); a11y testi, önce kırmızı
- [x] design/'daki ince ray axe'te temiz
