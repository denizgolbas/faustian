---
id: 6mzdqh
parent: vrgd9z
order: mnnn
title: "Docker · Ajan konteynerde çalışır: 'Bu bilgisayarda' / 'Konteynerde (yalıtılmış)' seçicisi, devcontainer.json, konteynerde terminal ve dosya gezme"
status: todo
flags: [p3, hub, opus, dgw, secici, guvenlik]
blockedBy: [zzkypd, srgfc4, xxn13c, 0tp3s2]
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
size: L
tool: claude
---
Ajanın nerede çalıştığı bir seçicidir: bu bilgisayarda ya da yalıtılmış bir konteynerde. Dev container (`devcontainer.json`) desteklenir. Yalıtım güvenlik işidir.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Docker · Hizmet genişletme: imaj, volume, ağ, … (zzkypd); Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); Oturum açma kartı ve docker exec arka ucu (xxn13c); Seçici sözleşmesi: her otomatik seçimin elle s… (0tp3s2)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 26 (P3) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Ajan başlatırken 'Bu bilgisayarda' / 'Konteynerde (yalıtılmış)' seçicisi editörde, `faustian start --in container`, start_agent ve telefonda; kullanılan yer sohbet başlığında (test)
- [ ] devcontainer.json olan klasörde kapsayıcı kuruluyor, ajan içinde çalışıyor, hesap anahtarı yalnız salt okunur bağlanıyor (test)
- [ ] Konteynerdeki ajan konteyner dışına yazamıyor (yalıtım testi: ev klasörüne yazma denemesi reddediliyor)
- [ ] Konteynerde terminal ve dosya gezme editörde, CLI'de (`faustian docker shell/ls/cp`) ve telefonda (salt okunur gezme) çalışıyor
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
