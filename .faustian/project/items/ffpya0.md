---
id: ffpya0
parent: zy2eac
order: zzzzn
title: "İşler (zamanlanmış görevler) faustiand'da: zamanlayıcı kayıtları, izin listesi, sınırlar, v2 işlerinin devri"
status: todo
flags: [p2, hub, opus]
blockedBy: [srgfc4, vymb19]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-24T10:52:21Z
rev: 3
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
v2 işleri (`jobs/*`): launchd / systemd kullanıcı zamanlayıcısı / Görev Zamanlayıcı kayıtları v2 uygulamasının yolunu gösteriyor. v3'te bu kayıtlar faustiand'a (ya da `faustian job run`'a) yönelmeli ve v2'den devralınmalı. İzin listesi ve sınırlar güvenlik işidir.

Kapsadığı eşitlik satırları: JOB-01, JOB-02, JOB-03, JOB-04, JOB-05, JOB-07 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); faustiand yaşam döngüsü: kilit, hub.json, boşt… (vymb19)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); CLI v2 eşliği III-b: proje, iş, bilgisayar, ci… (z0a793)
- Dalga: 23 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] v2 jobs, jobs-hub, jobs-schedule, jobs-runview testleri faustiand'a karşı geçiyor
- [ ] Uygulama kapalıyken zamanlanmış iş çalışıyor: macOS launchd, Linux systemd kullanıcı zamanlayıcısı, Windows Görev Zamanlayıcı (CI'da üç işletim sistemi)
- [ ] v2'nin kayıtları v3'e devrediliyor; geçişten sonra her iş tam bir kez çalışıyor, eski kayıt kalmıyor (T-2.4 ile birlikte)
- [ ] İzin listesi dışındaki istek çalıştırmayı 'seni bekliyor' yapıyor ve bildirim gidiyor; ajan iş oluşturamıyor ve değiştiremiyor (test)
- [ ] Store güncellemesinden sonra işler ve MCP sunucusu çalışmaya devam ediyor (msstore testi)
- [ ] jobs.* sınırları (aynı anda, hesap başına, süre, günlük token ve maliyet, en az kalan kota, sessiz saatler, transkript günü) limit kaydından okunuyor; ajan gevşetemiyor (test)
