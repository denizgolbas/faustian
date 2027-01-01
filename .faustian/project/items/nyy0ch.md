---
id: nyy0ch
parent: 37fmyg
order: jg
title: "Deneme S4: editör çekirdeği (rope, çapalar, çoklu imleç)"
status: accepted
flags: [p0, editor]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-30T09:56:55Z
rev: 9
account: claude-ravenbord
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Atılacak deneme kodu (ayrı, geçici bir depoda). sum-tree rope + çapa (anchor) + yazarlı işlem günlüğü; 100 MB dosya; 10 imleç; anlık görüntüde tree-sitter yeniden ayrıştırma.

Kaynak: plan/00-master-plan.md §5 P0, S4 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/04-editor-core.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,7 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-S4-01** Deneme deposunda `kod_*` çalışma alanını kur, `gpui_sum_tree`'yi içe al, `cargo-deny` lisans denetimini ekle — S, P0
- **ED-S4-02** `kod_rope`: parçalı rope, `TextSummary`, bayt/karakter/UTF-16/satır dönüşümleri — M, P0; bağlı: ED-S4-01
- **ED-S4-03** Rope'u dosyadan paralel kur; 1 MB / 100 MB açılış ve bellek ölçümü, parça boyu ayarı — S, P0; bağlı: ED-S4-02
- **ED-S4-04** `kod_text`: fragment ağacı, `Anchor`, yazar etiketli işlemler, Lamport saati — L, P0; bağlı: ED-S4-02
- **ED-S4-07** Çoklu imleç: 10 ve 100 imleçte tek işlemle yazma, ölçüm — S, P0; bağlı: ED-S4-04

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (5 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 5 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenbord` (ravenbord). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok

29 Aralık: S4 raporu (z68jk3) j42x8a'nın sayılarını bekliyor.
