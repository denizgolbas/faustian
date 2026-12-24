---
id: nxx60h
parent: sks0er
order: zzzzy
title: "Taşıma: VS Code durumu ve ayarları, Store ayarları, gizli değerler"
status: todo
flags: [p1, release, opus]
blockedBy: [057pss, ydm9g7, hmas36, shb3jd, qcvmj2, z3gr7n, xbk5ff]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-ravenboard
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-retrocket
reviewModel: fable
size: M
tool: claude
---
v2 çalışırken `state.vscdb` kopyası okunur, her anahtar eşlenir ya da "atıldı" diye raporlanır; Windows'ta Store v2'nin sanallaştırılmış AppData'sından ayarlar; dışa aktarılan tünel jetonu anahtarlığa taşınır.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,4 kişi-hafta):
- **MIG-1.4** VS Code durumu: `state.vscdb` okuyucu, globalState/workspaceState eşleme, ayar tablosu — M, P1; bağlı: MIG-1.1, P1-2 settings store
- **MIG-1.5** Windows: Mağaza v2'nin sanallaştırılmış AppData'sından ayar okuma — S, P1; bağlı: MIG-1.4, REL-1.12
- **MIG-1.6** Gizli değerler: dışa aktarılan tünel jetonunu anahtarlığa taşı — S, P1; bağlı: V2G-1, MIG-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-retrocket` (retrocket); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Faustian Preview kimliği ve içe aktarıcı (057pss); Uygulama, pencere, Workspace varlıkları; state… (ydm9g7); İşletim sistemine göre pencere çerçevesi (traf… (hmas36); Üst çubuk: proje seçici, palet alanı, telefon/… (shb3jd) ve 3 madde daha
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 18 (P1) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~33 saat** (aralık 12–80 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] MIG-1.4: Reads a copy of `state.vscdb` while v2 runs. Every §2.5 key is mapped or reported as dropped. The `faustian.*` settings table is applied with validation. The tab colour keys are dropped. The report lists everything skipped.
- [ ] MIG-1.5: On a CI VM with the v2 Store package installed, Preview reads the settings from the other package's `LocalCache`. If access is refused, the import skips settings with a clear note (test both).
- [ ] MIG-1.6: With a V2G-1 export, the token lands in the OS keychain under the Preview service and `secrets.json` is deleted. Without it, the settings page asks for the token. Tested on 3 OSes.
