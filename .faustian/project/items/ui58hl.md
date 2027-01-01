---
id: ui58hl
parent: sks0er
order: "zzzzzzzzzzx"
title: "Windows: npm'in .cmd kalıbı olan program (claude.cmd vb.) okunup node.exe ile betiği olarak başlatılıyor (v2 eşliği)"
status: running
flags: [p2, hub, opus, guvenlik]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-31T07:40:00Z
updated: 2027-01-01T11:45:00Z
rev: 2
account: claude-ravenbord
---
#1276 (o29j8t B) ile .cmd/.bat ajan programı reddediliyor: cmd.exe argümanları yeniden okur (BatBadBut, CVE-2024-24576). spec.rs `which` de söylüyor: "a `.cmd` cannot yet be the adapter's `claude`: v2 reads the script it wraps". npm ile kurulmuş araçlar Windows'ta yalnız .cmd kalıbıyla PATH'te; v2 kalıbı okuyup sardığı betiği node.exe ile başlatıyor. v3'te bu yok: npm ile kurulmuş bir araç Windows'ta ajan ya da adaptörün `claude`'u olamıyor.

- [ ] v2'nin kalıp okuma kuralı (hangi satır biçimleri, %~dp0, node yolu) belgelendi ve aynısı v3'te; tanınmayan kalıp açık hatayla reddediliyor, cmd.exe'ye hiç düşülmüyor
- [ ] Test: npm'in ürettiği gerçek bir .cmd kalıbından node.exe + betik çıkıyor; argümanlar cmd'den geçmiyor (kırmızı: bugün ret)
