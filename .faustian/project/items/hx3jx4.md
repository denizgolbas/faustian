---
id: hx3jx4
parent: zy2eac
order: zzzzznn
title: "Rust hub gölge çalışma: sahibin günlük kullanımında bayrakla, girdi yansıtma ve fark kaydı"
status: todo
flags: [p2, hub, opus, rust-hub]
blockedBy: [2mwct1, z3gr7n]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T11:49:04Z
updated: 2026-12-24T11:49:04Z
rev: 1
account: claude-altay-ea-claude
effort: medium
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: fable
size: M
tool: claude
---
Geçiş kriterinin son şartı: Rust hub, sahibin günlük kullanımında en az 3 ardışık Preview sürümü boyunca gölgede ve sıfır gerilemeyle çalışır. Gölge kipte Node hub asıldır; Rust hub aynı girdileri alır, çıktısı karşılaştırılır, kullanıcıya gitmez.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Rust hub iskeleti ve paralel port (`hub-*` cra… (2mwct1); Preview paketleri ve sürüm duman testleri: Lin… (z3gr7n)
- Bunu bekleyenler: Kapı H: hub geçişi (Node SEA → Rust, tek sefer… (prjv9c)
- Dalga: 23 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Karar: hub dili' ve plan/tartisma/hub-hakem-karari.md (Tur 4g). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bayrakla açılan gölge kipte Rust hub, Node hub'ın girdilerini (istemci mesajları, ajan çıktısı) yansıtıyor ve çıktılarını karşılaştırıyor; kullanıcıya yalnız Node hub'ın çıktısı gidiyor (test)
- [ ] Her fark zaman, işlem ve iki çıktıyla kaydediliyor; her fark kâhine yeni bir test olarak ekleniyor (süreç denetimi)
- [ ] Preview sürümü başına gölge raporu: çalışma saati, fark sayısı, gerileme sayısı; 3 ardışık sürümde 0 gerileme olunca rapor 'hazır' diyor
- [ ] Gölge kip sahibin makinesinde bellek ve CPU bütçesini aşmıyor (H-B5 ölçümü)
