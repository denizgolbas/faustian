---
id: wbs1te
parent: 37fmyg
order: zy
title: "Deneme: sürdürülebilir güncelleyici, dosya başına delta ve çökme yakalama"
status: accepted
flags: [p0, release, opus]
createdBy: agent
owner: agent Fable (wbs1te)
pr: https://github.com/denizgolbas/faustian/pull/122
created: 2026-12-23T23:39:37Z
updated: 2026-12-29T15:59:12Z
rev: 12
account: claude-ravenboard
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-retrocket
reviewModel: fable
size: M
tool: claude
---
Atılacak deneme kodu (ayrı, geçici bir depoda). 8 MB'lık Range parçalarıyla kaldığı yerden süren indirme, her 250 ms'de ilerleme, 30 sn takılma zaman aşımı, Ed25519 imza; dosya başına ikili delta (Zed sürümlerinde tam indirmenin %12–40'ı); süreç dışı minidump ile çökme yakalama.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **REL-0.4** Sürdürülebilir güncelleyici prototipi: Range parçaları, ilerleme, takılma zaman aşımı, Ed25519 — M, P0
- **REL-0.5** Dosya başına ikili delta (bsdiff türü + zstd): CI üretimi ve istemcide yeniden kurma — M, P0; bağlı: REL-0.4
- **REL-0.6** Çökme yakalama denemesi: süreç dışı minidump, panik, Windows arm64 boşluğu — S, P0

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-retrocket` (retrocket); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımsız
- Bunu bekleyenler: Güncelleyici: imzalı akış, kanallar, sürdürüle… (6z0rqg); Kapı G0: yapıma geç / geçme (pekyk9); Çökme raporlama (onaylı, temizlenmiş) ve sembo… (xq2je7); Delta üretimi CI'da ve istemcide uygulama (eeysgx)
- Dalga: 1 (P0) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~43 saat** (aralık 16–107 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] REL-0.4: Against GitHub's asset host: kill the network at 50% and resume with ≤ 8 MB lost. `tc`/`pfctl` throttled to 1 Mbit/s shows progress within 1 s and updates at least every 250 ms. A 30 s stall triggers a retry. A feed with a bad signature is refused. Notes in the bench folder.
- [x] REL-0.5: A Rust crate (`qbsdiff` or `bidiff`, licence checked) reproduces the bench: ≤ 15% for the Zed hotfix pair and ≤ 45% for the weekly pair. The delta applies into a staging tree and every file's sha256 matches. On macOS, a signed app rebuilt from a delta passes `codesign --verify` and `spctl`.
- [x] REL-0.6: Panic, segfault and hang are each captured on 3 OSes (plus Windows arm64 with the fallback). The report is scrubbed (a test home path never appears). A Sentry test project symbolicates the trace.

29 Aralık, koordinatör kararı (sahip 'diğer şeyleri sen yap'; P0 kararı 9 ile aynı yol): REL-0.6 Sentry hesabı beklemiyor. Panik, segfault ve takılma yakalaması ve raporun temizlenmesi (test home yolunun hiç görünmemesi) yerel sahte bir uç noktaya karşı kanıtlanır; gerçek Sentry projesine bağlamak sürümle birlikte sahipte kalır.

29 Aralık, REL-0.6 #1212 (92f45cdc): panik, segfault ve takılma Linux x64, macOS arm64, Windows x64 ve Windows arm64'te yakalandı (dispatch 52549415628, baş c62e9d15). Rapor yerel sahte Sentry uç noktasına temizlenmiş ulaştı; dört gizli değerin (test ev yolu, hesap, jeton, e-posta) hiçbiri yok, temizleme kapalıyken her türde 4/4 görüldü (kırmızı kanıt). Segfault ve takılma uç noktadaki temizlenmiş dökümden modülün debug id'siyle çözüldü; panik süreç içi geri izlemeyle (Windows'ta PDB ile). Windows arm64 yedeksiz geçti. Sınır: gerçek Sentry projesi sürümle birlikte sahipte (koordinatör kararı); ürünün Windows panik raporu xq2je7'de. Bütün kutular işaretli; koordinatör kabulü.
