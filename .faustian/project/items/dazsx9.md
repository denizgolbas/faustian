---
id: dazsx9
parent: b02v7z
order: "zzzzzzzzzzv"
title: "Ajan terminalini devral (⌥⌘T): ACP terminal: true, yalnız terminal/create kullanan araçlarda"
status: todo
flags: [p3, hub, ui, opus, guvenlik]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-31T05:00:00Z
updated: 2026-12-31T05:00:00Z
rev: 1
account: claude-ravenbord
---
m8yolw'den ayrıldı (31 Ara). Claude Code ACP adaptörü (claude-agent-acp 0.116.0) terminal/create çağırmıyor; Bash'i kendi içinde çalıştırıp yalnız _meta.terminal_output yansıması gönderiyor. Devralma ancak terminal/create kullanan bir araçta anlamlı. Beklemede: hangi aracın kullandığı doğrulanana kadar başlanmaz; terminal: true onayı o zaman verilir (plan/05-deep §6.1 madde 4).

Kararlar (dvvkc0 planı, 31 Ara): devirden sonra da süreçler ajanın (Linux'ta agent-<n> cgroup'unda doğar; zincirde sohbetin Known'u); devirde bekleyen wait_for_exit {exitCode: null}, output'a son satır; bant kullanıcıya yeni terminal açmasını söyler; cgroup'a yazan faustiand alt komutu dışarıdan bir sohbetin grubuna girmeye yaramaz (test).

- [ ] terminal/create kullanan bir ACP aracı doğrulandı (adı, sürümü, kanıt) ya da madde düşürüldü
- [ ] terminal: true; terminal/create hub PTY'si purpose agent, ajanın ağacında; devirden önce term.input reddi (kırmızı kanıt)
- [ ] term.takeOver; ⌥⌘T çekmecede devralıyor; 3 işletim sisteminde drive testi
