---
id: kf6mbg
parent: zy2eac
order: fu
title: "Ajan incelemesi: parça parça kabul · ret · sor"
status: todo
flags: [p2, editor, opus]
blockedBy: [3j7e6v, epykpd, avj5r5]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 3
size: L
---
Ajan değişiklik kümeleri (ACP araç çağrıları ve dosya izleyiciden), satır içi renkli parçalar, Kabul · Ret · Sor düğmeleri, hepsini incele görünümü, herhangi bir tabana karşı yan yana fark, ajan işaretleri.

Kaynak: plan/00-master-plan.md §5 P2 madde 2 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/04-editor-core.md §3.9–3.10. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 3,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-M1-13** `MultiBuffer`: alıntılar, anlık görüntü, `MultiAnchor` — L, P2; bağlı: ED-M1-02
- **ED-M1-14** `MultiBuffer` üzerinden düzenleme: tampon başına tek transaction — M, P2; bağlı: ED-M1-13
- **ED-M1-49** Satır içi inceleme arayüzü: ajan rengi, Kabul / Reddet / Sor, klavye — M, P2; bağlı: ED-M1-47, ED-M1-34
- **ED-M1-50** Tümünü incele çoklu tampon görünümü (tembel yükleme) — M, P2; bağlı: ED-M1-13, ED-M1-49

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — inceleme zinciri: Yeniden oynatma, ReviewStore,  → **bu iş** → Yan yana diff, ajan işaretleri
- Önce bitmesi gerekenler: Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v); Görüntü haritası ve editör görünümü (GPUI) (epykpd); Yeniden oynatma, ReviewStore, atıf ve red bild… (avj5r5)
- Bunu bekleyenler: LSP özellikleri II: yeniden adlandırma, ipuçla… (8h49b6); Kapı G2: kapalı beta tamam (dfcm3g); LSP özellikleri I: tanılar, hover, tanıma git,… (k848at); Dosya ağacı, dosya bulucu ve proje araması (npw0wm); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Editör ölçüm senaryoları ve PR komut sayımı (B… (p82967)
- Dalga: 21 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Bir ajanın tek bir çağrısı, sonraki düzenlemeleri bozmadan geri alınabiliyor
- [ ] Diskten gelen ajan düzenlemeleri doğru ajana bağlanıyor
- [ ] Çakışmada sessiz üzerine yazma yok
- [ ] ED-M1-13: proptest: multi offsets map to buffer offsets and back. Removing an excerpt makes its anchors resolve to `None`
- [ ] ED-M1-14: Unit test: an edit spanning 3 excerpts of 2 buffers gives 2 transactions with the same author
- [ ] ED-M1-49: F-REV-1, F-REV-2 and F-REV-5 pass. Each button has a `test_id`
- [ ] ED-M1-50: F-REV-4 passes. B22 bench: 500 files and 10,000 hunks give a first frame ≤ 200 ms and 0 dropped frames while scrolling
