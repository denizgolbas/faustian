---
id: prjv9c
parent: zy2eac
order: zzzzznnn
title: "Kapı H: hub geçişi (Node SEA → Rust, tek seferde)"
status: todo
flags: [fable, rust-hub]
blockedBy: [w0mzyq, hx3jx4]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T11:49:04Z
updated: 2026-12-24T11:49:04Z
rev: 1
account: claude-altay-ea-claude
effort: medium
mode: plan
model: fable
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Hub dili kararının geçiş kapısı. Hepsi birden tutunca hub tek seferde Rust'a geçer: kâhin %100 yeşil (üç işletim sistemi ve ekransız Linux), iletim tablosu boş, H-B5 ve bellek bütçeleri tutuyor, Rust hub sahibin günlük kullanımında en az 3 ardışık Preview sürümü boyunca gölgede sıfır gerilemeyle çalıştı. Kriter alfadan önce tutarsa alfa Rust ile çıkar. Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir. Boru devri (D7) bu geçişle gelir.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: medium` · `mode: plan`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: plan: yalnız okur ve rapor yazar, dosya değiştirmez.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kâhin düzeneği: v2 kara kutu hub testleri deği… (w0mzyq); Rust hub gölge çalışma: sahibin günlük kullanı… (hx3jx4)
- Dalga: 24 (P2) · süre: ~0,2 kişi-hafta (insan ölçeği) · **ajan ~2 saat** (aralık 2–2 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Karar: hub dili' ve plan/tartisma/hub-hakem-karari.md (Tur 4g). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Kâhin %100 yeşil: macOS, Windows, Linux ve ekransız Linux (CI kanıtı)
- [ ] İletim tablosu boş (`oracle report --json` kanıtı)
- [ ] H-B5 ve bellek bütçeleri Rust hub'da tutuyor (09 ölçüm düzeneği)
- [ ] 3 ardışık Preview sürümünde gölge raporu 0 gerileme (K3 raporları)
- [ ] Sahip geç dedi; geçiş tek sürümde, karışık hub yok
