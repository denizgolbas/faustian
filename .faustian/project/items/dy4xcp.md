---
id: dy4xcp
parent: hexhor
order: "dq"
title: "Sohbetin ajanı bu bilgisayardaki MCP sunucularını kullanıyor"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T07:57:15Z
updated: 2026-12-30T07:57:15Z
rev: 1
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1224
---
98k3ly 2. adım (#1224): yeni ve devralınan sohbetin ajanına, o hesap ve klasör için bulunan MCP sunucuları v2'nin sırasıyla veriliyor (önce Faustian'ın kendi sunucusu). Kapatılmış, hesaba verilmemiş, aracın kendisinin okuduğu ve komutu bulunmayan sunucular verilmiyor. Anahtarlar yalnız ajana gidiyor, log'da yalnız adlar var. Başlamayan sunucu sohbetteki "N MCP sunucusu bu sohbette kullanılamıyor" satırında çıkar. Gerçek uygulamada henüz denenmedi. Ayarlar bölümü 3. adımda.

- [x] Ajan bu bilgisayardaki sunucuları alıyor; anahtarlar log'a girmiyor (test mcp_servers.rs)
