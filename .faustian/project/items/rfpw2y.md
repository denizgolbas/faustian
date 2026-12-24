---
id: rfpw2y
parent: bgrx3g
order: v
title: "Test T-3.5: betikli geçiş provası (üç işletim sistemi)"
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
v2 biçiminde gerçekçi veriyle bir sanal makine → v3'e güncelle → denetimler → v2'ye geri dön → denetimler. MSIX 2.x → 3.x yükseltmesi uygulama verisini koruyor. 08 risk 4 listesindeki (v2'nin ~/.faustian dışına yazdığı) her yerin bir denetimi var.

Kaynak: plan/00-master-plan.md §5 P3 madde 6 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 33 (P3) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Prova macOS, Windows ve Linux'ta yeşil
- [ ] MSIX yükseltmesinde veri korunuyor
- [ ] v2 yuvaları listesinin her satırı denetleniyor
