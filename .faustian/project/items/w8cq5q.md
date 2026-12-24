---
id: w8cq5q
parent: sks0er
order: xm
title: "Kapı G1: iç kullanım tamam"
status: todo
flags: [fable]
blockedBy: [c1ef6v, ydm9g7, hmas36, shb3jd, qcvmj2, g3y7t7, 6ywhky, d8514d, srgfc4, m9wvsn, 63d8g9, g19yb1, fpbz85, xxn13c, xssa3k, 057pss, 6z0rqg, xbk5ff, rmt1nm, j66e58, amv2br, eaaknp, egt6g1, hnka7x, s8svxg, erfmnc, 79sv81, rfmv8x, zzn1p8, 460n92, zrwa3g, 415m81, xgnyww, ktn3hv, 3j15ct, ap8j9e, s0dggk, c98tv5, vymb19, vmsjzd, zzweap, drtzqw, 53gdeb, ea2rmp, xrt7x3, vax89e, ptvskp, nn6yff, kzejng, v57vpn, 9k7wqw, 00fyzh, gymy0f, 3d71k6, 3n1by1, n0da5z, p6ps4v, vzc23z, gehhva, k3mpm5, eeysgx, xq2je7, z3gr7n, nxx60h, f49pby, et1qss, knsxff, 4s209w, c5jpnq, gg70kv, e3zy5s, ftzhrg, 5j249t, yxmpaj, 7mjda6, xvdtst, c436nc, z5s6ps, 1kbrgt, kji5r2, forgt9, tyoqxi, orm6oj, j7br22, 7mbds8, dvvkc0, 9m2nc5, btdpg3, 0tp3s2, 0zx3k0, r88avc]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:52:21Z
rev: 13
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

Kaynak: plan/00-master-plan.md §5 P1, Gate G1 (Türkçesi: plan/00-ana-plan-tr.md). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: plan`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: plan: yalnız okur ve rapor yazar, dosya değiştirmez.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Rust çalışma alanı, lisans kuralları ve perfor… (c1ef6v); Uygulama, pencere, Workspace varlıkları; state… (ydm9g7); İşletim sistemine göre pencere çerçevesi (traf… (hmas36); Üst çubuk: proje seçici, palet alanı, telefon/… (shb3jd) ve 87 madde daha
- Bunu bekleyenler: faustian-server paketi, imzalı kurulum betikle… (5xfp0y); faustian diff, open --wait, proje maddesi komu… (hsshy9); CLI cihaz, Docker, ajan tarayıcısı ve önizleme… (rc0bns); CLI telefon eşleme (QR), sürücü, ajan rehberi … (t76b31) ve 5 madde daha
- Dalga: 22 (P1) · süre: ~0,2 kişi-hafta (insan ölçeği) · **ajan ~2 saat** (aralık 2–2 sa; plan/15 Tur 3b) · **kritik yolda**
- Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Sahip Preview'ı 2 hafta her gün gerçek sohbetlerle kullandı
- [ ] Gerçek ~/.faustian içe aktarıldı, v2 dosyaları değişmedi
- [ ] Çökme raporu uçtan uca çalışıyor
- [ ] Güncelleme 3 sürüm boyunca macOS, Windows zip ve Linux'ta çalıştı
- [ ] R-mac'te B1 ≤ 300 ms, B3 ≤ 600 ms, B13 ≤ 150 MB
- [ ] T3 tuştan ekrana gecikme raporu yazıldı
