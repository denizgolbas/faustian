---
id: dvvkc0
parent: sks0er
order: zzzzzzzzx
title: "Projeler ve iş maddeleri hizmeti faustiand'da: worktree, kabul / yeniden aç, plan, ajan kuralları"
status: running
flags: [p1, hub, opus, dgw]
blockedBy: [srgfc4, 6ywhky]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-30T13:44:15Z
rev: 13
account: claude-altay-ea-claude
effort: medium
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
v2'nin proje yönetimi (`workitems/*`, `projects.js`) eklenti sürecinde ve pencere sayfasında çalışıyordu. Sahip bu planı da Projeler'de yürütüyor; iç kullanım (G1) için gerekli.

Kapsadığı eşitlik satırları: PRJ-01, PRJ-02, PRJ-03, PRJ-04, PRJ-05, PRJ-06, PRJ-07 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); Kabuk adası: sayfaların taşınması ve yeni tasa… (6ywhky)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q); CLI v2 eşliği III-b: proje, iş, bilgisayar, ci… (z0a793); Worktree · Hizmet ve CLI: liste (sohbet, dal, … (frab1w)
- Dalga: 14 (P1) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] v2 workitems ve workitems-hub testleri faustiand'a karşı geçiyor; workitems-agents ve workitems-close (v2'nin pencere protokolüyle sohbet tutan fakeWindow'u) manifest'te not_equivalent, her v2 kontrolünün v3 karşılığı test adıyla "why"da
- [ ] Madde başlat: kendi dalında ve worktree'sinde ajan açılıyor (E2E); Kabul / Yeniden aç ilerlemeyi (3/5) hub'da güncelliyor (hub testi an_accepted_or_reopened_item_moves_its_parents_progress, #1255; roll-up altın dosyası oracle 52750326235); ekranda gösterimi seocgl
- [ ] create_project klasör kuralları (ev klasörü yok, klasör başına bir proje) ve agentsMayCreate, agentsMayClaim, closeFinishedChats ayarları v2 ile aynı (test)
- [x] Bu planın .faustian/project dosyaları v3'te kayıpsız açılıyor; madde dosyası ve günlük biçimi aynı (altın test)
- [x] İş maddesi başına araç, hesap, model, efor, kip madde sayfasında seçiliyor; ajan yazamıyor (#1088 testi); seçilen değerler maddenin ön bilgisinde saklanıyor (E2E). `faustian item set` z0a793'te (o29j8t'yi bekler)
- [x] Madde sınırları (çağrı başına 50, sohbet başına 200, sürüm 30) ve closeFinishedChats limit kaydından okunuyor (test)
