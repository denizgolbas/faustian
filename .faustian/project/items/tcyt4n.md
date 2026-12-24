---
id: tcyt4n
parent: kthd20
order: ff
title: v2 kimliklerini devral
status: todo
flags: [p4, release, cli, opus]
blockedBy: [bykmte]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:24:03Z
rev: 8
account: claude-ravenboard
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: M
tool: claude
---
Paket kimliği, Store ürünü, snap "faustian", ~/.faustian (önce yedek, sonra schema.json ve owner.json), hub anahtarı (telefonlar yeniden eşleşmez), iş alarmı, MCP başlatıcısı, CLI, URL şeması.

Kaynak: plan/00-master-plan.md §5 P4 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/08-platforms-release.md §6.2. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 0,8 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **CLI-4.1** Kimlik devri: `faustian` adı, PATH bağlantıları, alarm ve MCP sarmalayıcısı — M, P4; bağlı: P4 cutover

Kaynak (tur 2): plan/12-round2-decisions.md; plan/11-cli-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · QR'da EndpointId, anahtar döndürme,… (bykmte)
- Bunu bekleyenler: Kademeli dağıtım ve acil durdurma (kzc5wk); v2'ye geri dönüş yolu (rvha2w); Kapı G4: 3.0 herkese (wvzzye)
- Dalga: 38 (P4) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Devralmadan önce ~/.faustian'ın tam yedeği alınıyor; geri yükleme testi geçiyor
- [ ] Telefonlar ve bağlı bilgisayarlar yeniden eşleşmeden çalışıyor
- [ ] Geçiş sırasında zamanlanmış her iş tam bir kez çalışıyor (iki uygulamalı CI testi)
- [ ] CLI-4.1: After a v2 → v3 update on 3 OSes, `faustian` is v3. The v2 compat corpus passes on the release candidate. `~/.faustian/bin/faustian-mcp` and the jobs alarm point at v3, and a job runs once.
