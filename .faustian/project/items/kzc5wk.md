---
id: kzc5wk
parent: kthd20
order: kk
title: Kademeli dağıtım ve acil durdurma
status: todo
flags: [sonnet]
blockedBy: [tcyt4n]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:24:03Z
rev: 6
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
%10 → %50 → %100, en az bir hafta; bir sürümü "geri çekildi" işaretleme denendi; v2 güncelleyicisi yedekli onay penceresi gösterir.

Kaynak: plan/00-master-plan.md §5 P4 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/08-platforms-release.md §5. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: v2 kimliklerini devral (tcyt4n)
- Bunu bekleyenler: Kapı G4: 3.0 herkese (wvzzye)
- Dalga: 39 (P4) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Acil durdurma Preview kanalında denendi: akış geri çekildikten sonra 1 saat içinde yeni kurulum 0
- [ ] Her dağıtım adımında çökmesiz oturum oranı panoda; eşiğin altındaki adım kendiliğinden duruyor (test)
- [ ] T-4.3: %10 → %50 → %100 kovaları, durdurma ve v2'ye dönüş yolu deneme güncelleme akışına karşı test edildi
