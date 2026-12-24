---
id: 2mwct1
parent: sks0er
order: zzzzzzzzztn
title: "Rust hub iskeleti ve paralel port (`hub-*` crate'leri; kritik yol dışı, yalnız CI ve bayrakla)"
status: todo
flags: [p1, hub, opus, rust-hub]
blockedBy: [w0mzyq, s0dggk, vmsjzd, zzweap]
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
size: L
tool: claude
---
Hub dili kararı: Rust hub ilk günden paralel yazılır, kritik yol dışında. Alfa ve geçişe kadar her sürüm Node SEA hub ile çıkar; Rust hub yalnız CI'da ve bayrakla açılır. Karışık (Rust + Node çocuk) ya da boğma düzenli hub hiç çıkmaz. Editör gözden geçireninden pay almaz: gözden geçiren editör akışının hesabı değildir. Bu madde büyüktür; ajan işe başlarken alt maddelere böler (kâhin yüzdesi ilerlemenin ölçüsüdür).

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kâhin düzeneği: v2 kara kutu hub testleri deği… (w0mzyq); faustian-proto crate'i: zarf, hata kodları, ND… (s0dggk); faustian-proto ve faustian-link crate'leri (un… (vmsjzd); faustiand tel katmanı ve gözlem: çerçeveler, ş… (zzweap)
- Bunu bekleyenler: Rust hub gölge çalışma: sahibin günlük kullanı… (hx3jx4)
- Dalga: 13 (P1) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Karar: hub dili' ve plan/tartisma/hub-hakem-karari.md (Tur 4g). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `hub-*` crate'leri tek kopya kilidini alıyor, `hub.json` yazıyor, ui / cli / mcp / telefon rollerini aynı şemayla karşılıyor (kâhin `--hub=rust` ilk testleri yeşil)
- [ ] İletim tablosu (`oracle report`) Rust'ta olmayan her işlemi listeliyor; tablo yalnız küçülüyor (CI kuralı: büyürse kırmızı)
- [ ] Rust hub hiçbir yayın paketinde varsayılan değil; yalnız `FAUSTIAN_HUB=rust` bayrağıyla ve CI'da açılıyor (paket denetimi)
- [ ] Oturumlar, Link, telefon, işler, Docker ve cihazlar için kâhin yüzdesi her gece raporlanıyor
