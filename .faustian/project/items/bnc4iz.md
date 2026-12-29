---
id: bnc4iz
parent: hexhor
order: "d7"
title: "Ajanlar proje açabilsin (Ayarlar, kapalı başlar)"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/969
created: 2026-12-28T00:36:24Z
updated: 2026-12-28T17:07:42Z
rev: 4
account: claude-retrocket
---
v3'te birleşti (#969, hub tarafı #934 ve #960). Ayarlar › Ajanlar ve hesaplar'da "Ajanlar proje açabilsin" anahtarı var, kullanıcı açana kadar kapalı. Açıkken bir ajan yalnız kendi klasöründe, onun içindeki bir klasörde ya da ulaşabildiği bir sohbetin klasöründe proje açabiliyor; başka yerde reddediliyor ve hiçbir şey yazılmıyor. "X ajanı proje açtı" bildirimi henüz yok.

#1018: bir ajan yeni proje açınca kullanıcıya bildiriliyor; bildirimde "Aç" (projeyi açar) ve "Kapat" düğmeleri var.

#1051: ayar kapalıyken ajan proje açma aracını hiç görmüyor; açılınca görüyor.

#1147 (v3 f11d1acf): macOS 15'te bu bildirim sohbetin solunda kalan yere sığdırılınca o genişlikte çiziliyor; önce bazen sohbetin üstüne biniyordu.
