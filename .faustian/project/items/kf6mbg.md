---
id: kf6mbg
parent: zy2eac
order: fu
title: "Ajan incelemesi: parça parça kabul · ret · sor"
status: todo
flags: [p2, editor, dgw]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:58:00Z
rev: 6
account: claude-ravenbord
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Ajan değişiklik kümeleri (ACP araç çağrıları ve dosya izleyiciden), satır içi renkli parçalar, Kabul · Ret · Sor düğmeleri, hepsini incele görünümü, herhangi bir tabana karşı yan yana fark, ajan işaretleri.

Kaynak: plan/00-master-plan.md §5 P2 madde 2 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/04-editor-core.md §3.9–3.10. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 3,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-M1-13** `MultiBuffer`: alıntılar, anlık görüntü, `MultiAnchor` — L, P2; bağlı: ED-M1-02
- **ED-M1-14** `MultiBuffer` üzerinden düzenleme: tampon başına tek transaction — M, P2; bağlı: ED-M1-13
- **ED-M1-49** Satır içi inceleme arayüzü: ajan rengi, Kabul / Reddet / Sor, klavye — M, P2; bağlı: ED-M1-47, ED-M1-34
- **ED-M1-50** Tümünü incele çoklu tampon görünümü (tembel yükleme) — M, P2; bağlı: ED-M1-13, ED-M1-49

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (4 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 4 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenbord` (ravenbord). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
