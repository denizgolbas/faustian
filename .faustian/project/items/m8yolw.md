---
id: m8yolw
parent: b02v7z
order: "zzzzzzzzzw"
title: "Ajan sekmesi (salt okunur): ajanın komut çıktısı çekmecede, ACP _meta.terminal_output yansıması"
status: accepted
flags: [p2, hub, ui, opus]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T12:05:48Z
updated: 2026-12-31T15:00:00Z
rev: 5
account: claude-ravenbord
pr: 1284
---
fpbz85'ten ayrıldı. design/KLAVYE.md ekran 16 (Terminal): ⌥⌘T "Ajan terminalini devral". v2'de yok; yeni özellik. Bugün `term.open`'ın `purpose`'u yalnız `user` ve `signin`.

İki PR (tahmin ~1 gün): (1) hub: `purpose: "agent"`, ajanın terminalini hub'a bağlama, şema, testler; (2) ekran: ⌥⌘T ile çekmecede devralma, 3 işletim sisteminde drive testi.

- [x] Ajanın Bash çıktısı (`_meta.terminal_output`/`terminal_info`/`terminal_exit`) hub'da purpose agent satırı; yalnız kanıtlı pencere görür, `term.input` reddedilir (şema, roundtrip, kırmızı kanıt)
- [x] Çekmecede kilitli ajan sekmesi (tasarım önce, design/app/screens); ⌥⌘T yalnız devralınabilir terminalde etkin, Claude Code sekmesinde bant nedenini söylüyor; 3 işletim sisteminde drive testi
