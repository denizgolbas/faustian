---
id: e6tthf
parent: vrgd9z
order: mnn
title: "Docker · MCP araçları, hub'da onay kuralı ve motor seçici (Desktop, OrbStack, Colima, Podman, uzak)"
status: todo
flags: [p2, hub, opus, dgw, secici]
blockedBy: [zzkypd, 2fv6gv, 0tp3s2]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Ajanların Docker araçları: okuma serbest; silme, durdurma, imaj itme gibi yıkıcı işler onay ister ve onay kuralı hub'dadır (her yüzey aynı kuralı kullanır). Motor seçici: Docker Desktop, OrbStack, Colima, Podman, uzak Docker (Bilgisayarlar altındaki sunucu). Kullanılan motor görünür.

Kapsadığı eşitlik satırları: DGW-01 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Docker · Hizmet genişletme: imaj, volume, ağ, … (zzkypd); Bilgisayarlar sayfası ve Link yönetimi: yetkil… (2fv6gv); Seçici sözleşmesi: her otomatik seçimin elle s… (0tp3s2)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 26 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] MCP Docker araçları: okuma araçları onaysız; yıkıcı araç kart açıyor, 2 dk cevapsızlık reddediyor; kural tek yerde (hub) ve CLI ile aynı (test)
- [ ] Motor seçici Ayarlar, `faustian docker engine`, MCP ve telefonda; kullanılan motor rozetle görünüyor; seçilen motor yoksa sessizce başkasına geçmiyor (0tp3s2 tablo testi)
- [ ] Uzak Docker: Bilgisayarlar altındaki sunucunun motoru seçilince işlemler orada çalışıyor; yetki Başlat ister (test)
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
