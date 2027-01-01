---
id: vcr45a
parent: sks0er
order: "zzzzzzzzzy"
title: "Madde kararları yalnız kanıtlı pencerede: item.accept, reopen, drop, setStatus (plan/19 §3)"
status: accepted
flags: [p1, hub, guvenlik, opus]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T12:40:32Z
updated: 2026-12-30T20:05:00Z
rev: 5
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1258
---
dvvkc0 yazarının bulgusu (30 Ara): `projects/write.rs` OPS'taki item.setStatus, item.accept, item.reopen, item.drop `cli` rolüne ve kanıtsız `ui`'ye açık. Ajanın kabuğundan çerezle bağlanan bir süreç maddeyi kullanıcı adına "accepted" yapabiliyor. "Ajan asla kabul etmez" kuralı bugün yalnız ajanın kendi yolunda (takım soketi, MCP araçları, model::may) tutuyor.

plan/19 §3'teki tek kapı (`proven_window`, kod `proven_window_only`) sahip kararları içindir; 3b'de item.answer listede. Kabul, yeniden açma, bırakma ve durumu accepted/dropped yapan setStatus da sahip kararıdır.

Bilinen sınır (plan/19 §4 "Diske doğrudan yazmak"): madde dosyaları diskte düz metin; aynı kullanıcı onları doğrudan değiştirebilir. Bu madde yalnız hub işlemleri yolunu kapatır.

- [x] item.accept, item.reopen, item.drop ve sahip durumuna (accepted, dropped, reopened) geçiren item.setStatus yalnız kanıtlı pencerede; cli ve kanıtsız ui `proven_window_only` alır (hub testi, önce kırmızı)
- [x] item.answer'ın 3b'deki kapıdan gerçekten geçtiği doğrulandı (hub.rs:5674, proven_window)
- [x] 3d taraması bu dört işlemi ayrıca sayıyor (izinleri projects/items, ui değil; plan/19 3d notu #1258'de); 3d'yi yazan kapatır
- [x] CLI eşliği (z0a793 `faustian item status`) için yol yazıldı: kanıtlı pencerede onay kartı ya da yalnız sahip olmayan durumlar
