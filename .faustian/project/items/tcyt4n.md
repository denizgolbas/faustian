---
id: tcyt4n
parent: kthd20
order: ff
title: v2 kimliklerini devral
status: todo
flags: [p4, release, cli]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-23T23:39:37Z
rev: 2
size: M
---
Paket kimliği, Store ürünü, snap "faustian", ~/.faustian (önce yedek, sonra schema.json ve owner.json), hub anahtarı (telefonlar yeniden eşleşmez), iş alarmı, MCP başlatıcısı, CLI, URL şeması.

Kaynak: plan/00-master-plan.md §5 P4 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/08-platforms-release.md §6.2. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 0,8 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **CLI-4.1** Kimlik devri: `faustian` adı, PATH bağlantıları, alarm ve MCP sarmalayıcısı — M, P4; bağlı: P4 cutover

Kaynak (tur 2): plan/12-round2-decisions.md; plan/11-cli-deep.md.

## Acceptance

- [ ] Tam yedek alındı
- [ ] Telefonlar ve bağlı bilgisayarlar yeniden eşleşmeden çalışıyor
- [ ] İşler bir kez çalışıyor
- [ ] CLI-4.1: After a v2 → v3 update on 3 OSes, `faustian` is v3. The v2 compat corpus passes on the release candidate. `~/.faustian/bin/faustian-mcp` and the jobs alarm point at v3, and a job runs once.
