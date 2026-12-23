---
id: nbhdjh
parent: 37fmyg
order: lc
title: "Deneme S5: uygulama paketinde Node hub ve Rust faustian-mcp"
status: todo
flags: [p0, hub]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-23T23:39:37Z
rev: 3
size: M
---
Atılacak deneme kodu (ayrı, geçici bir depoda). Hub Node SEA olarak uygulama paketinden çalışır; Rust ile yazılmış faustian-mcp, test/link-hub.test.js akışlarını geçer. Tur 2: bütün sohbetlere tek bir ortak `faustian-mcp serve` süreci (MCP-over-ACP, yerel HTTP ya da ince stdio rölesi); hub tek kopya kilidiyle çalışır.

Kaynak: plan/00-master-plan.md §5 P0, S5 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/05-agents-terminal-hub.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 1,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **HUB-01** Ajanların MCP yeteneklerini yokla (acp/http/stdio) — S, P0
- **HUB-02** Ortak faustian-mcp spike'ı: serve + stdio röle + acp röle — M, P0; bağlı: HUB-01
- **HUB-05** faustiand Node SEA açılışı ve tek kopya kilidi — S, P0

Kaynak (tur 2): plan/12-round2-decisions.md; plan/05-agents-terminal-hub-deep.md.

## Acceptance

- [ ] Hub paketten başlıyor
- [ ] Rust faustian-mcp akış testlerini geçiyor
- [ ] Node boyutu ölçüldü
- [ ] T-0.4: v2 hub testleri Node SEA hub'a karşı yeşil
- [ ] HUB-01: A script runs `initialize` on all seven tools and records `mcpCapabilities` and versions in a table in the plan folder
- [ ] HUB-02: `link-hub` and `mcp-agents` flows pass over all three transports with one `serve` process; RSS of `serve` with 20 chats and of one relay recorded
- [ ] HUB-05: The SEA starts from the app bundle on 3 OSes; 10 parallel starters → exactly one hub; `hub.json` written; stale socket cleared only by the lock holder
