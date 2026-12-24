---
id: dfcm3g
parent: zy2eac
order: xc
title: "Kapı G2: kapalı beta tamam"
status: todo
flags: [fable]
blockedBy: [cbw89k, e1yyhy, 5pe3xf, egez71, mdzfkp, 9782w1, 0393tx, a58qk6, npw0wm, n7aczp, d3yj51, c61vse, 9x20pc, jgysjx, nn5gz0, tk0f9a, 8zr5f3, 83p8kk, tjxfh0, 8wdysy, kjexwx, 8q00hq, 6s5pts, hsshy9, rc0bns, t76b31, 5xfp0y, gvqa6a, 0vte5j, bq3236, km0sqf, 7m0d9r, 43wc51, xk8jwj, dcsbn3, 3j3yhc, kyppq9, wvqdbr, z8sqwq, a8g8xb, xk18c4, mx7ft0, 30t1z4, p7tnh0, xn4zeb, rkqchg, sfr5ta, p82967, 392tnq, b0ct5z, g95szh, 6b969t, ffpya0, va2qqd, q80vmy, m9v7bv, 2fv6gv, k1szsc, j2czny, 90xbrh, 6nq8bx, z0a793, zzkypd, e6tthf, by65mt, c2yqgm, 5szx1c, tna78z, frab1w, tn8v3t, ccnvz3, dg59ey, m2d5mg]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T11:51:23Z
rev: 15
account: claude-altay-ea-claude
effort: high
mode: plan
model: fable
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Sahibin imzaladığı karar noktası.

Kaynak: plan/00-master-plan.md §5 P2, Gate G2 (Türkçesi: plan/00-ana-plan-tr.md). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: plan`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: plan: yalnız okur ve rapor yazar, dosya değiştirmez.
- İş türü: bağımlı
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k); kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Kullanıcı geri al/yinele: 300 ms gruplama, yaz… (5pe3xf); Seçmeli geri alma: undo_transaction, undo_ops,… (egez71) ve 69 madde daha
- Bunu bekleyenler: CLI dağıtımı ve olgunluk: Homebrew, winget, Tü… (5h9ca0); P3 · Açık beta (~3,5 ay) (bgrx3g)
- Dalga: 34 (P2) · süre: ~0,2 kişi-hafta (insan ölçeği) · **ajan ~2 saat** (aralık 2–2 sa; plan/15 Tur 3b) · **kritik yolda**
- Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] 01 §6 ilk gün listesinin her satırı v2-parity.yaml'da auto-green
- [ ] 2 hafta boyunca çökmesiz oturum ≥ %99,5
- [ ] §4'teki her kapı değeri (B1–B18) R-mac, R-win ve R-linux üzerinde art arda 7 gece tutuyor
- [ ] T3 tuştan ekrana gecikme raporu yazıldı
- [ ] Hata takipçisinde 'veri kaybı' etiketli açık kayıt 0
- [ ] Linux web adaları seçilen kurulumlarda çalışıyor
- [ ] T-2.9: çökmesiz oran yalnız en az örnekle sayıldı (işletim sistemi başına ≥ 1.000 oturum, ≥ 30 kurulum); canlı testler (simülatör, Docker) her gece
- [ ] T-2.1: "her v2 özelliği hâlâ çalışıyor" listesinin P2 satırları yeşil
