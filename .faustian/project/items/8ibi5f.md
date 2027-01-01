---
id: 8ibi5f
parent: sks0er
order: "zzzzzzzzzzn"
title: "Linux X11, IBus XIM: Esc ile iptal edilen okuma GPUI alanında işaretli kalıyor (IBus XIM sunucusu iptali bildirmiyor; bilinen platform sınırı)"
status: accepted
flags: [p3, editor, opus, gorunen]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T14:54:20Z
updated: 2027-01-01T21:40:00Z
rev: 6
account: claude-ravenbord
pr: 1275
---
y78ybh D1'de (#1248, 2mwct1) görüldü: IME matrisinde gpui yerinde ja ve zh `cancel` hücreleri kırmızı. IBus okumayı iptal ediyor ama GPUI'nin alanında okuma işaretli kalıyor (`marked: にほんご / 你好`, koşu 52760230536). Alan boş preedit gelince boşalıyor (aracın testi), yani kayıp GPUI 0.3.0'ın X11 XIM istemcisinde; tam yeri izlenmedi. ko yeşil (Hangul Escape'te heceyi işliyor). GPUI bizim yığınımız: editör ve her yerel alan Linux X11'de bundan etkilenir; sınıf "platform" değil "kütüphane (bizim)".

- [x] Kaybın yeri bulundu (XIM preedit-done / boş preedit-draw GPUI'ye ulaşıyor mu); düzeltme GPUI yamasıyla ya da alan tarafında; upstream'e rapor (GPL/AGPL kod kopyalamadan)
- [x] gpui ja ve zh `cancel` hücreleri EXPECTED_RED'de kind platform, doğru açıklamayla; upstream (IBus) rapor taslağı koordinatörde
