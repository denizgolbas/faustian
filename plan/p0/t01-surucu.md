# T-0.1 raporu: test sürücüsü denemesi (yf99c9; UI-S1.10)

Bu dosya T-0.1'in özeti; ayrıntı ve yöntem: [`spikes/yf99c9/RAPOR.md`](../../spikes/yf99c9/RAPOR.md). Kod: `crates/t01-driver`. PR: #166.

## Sonuç

Bir GPUI penceresi ve web adası, cargo özelliği `automation` ile açılan bir sürücüyle testlerden sürülebiliyor: `query`, `click`, `type`, `key`, `wait_for`, `island.query/click/type/wait_for/eval`. Gerçek fare ya da klavye yok, hiçbir pencere öne gelmiyor: yerel girdi GPUI'nin `Window::dispatch_event` / `dispatch_keystroke` yolundan, ada çağrıları köprü v0 üzerinden gidiyor. `wait_for` yalnız kare ve uygulama olaylarıyla uyanıyor (`evals == 1 + wakes`).

- **Linux ve Windows: CI'da**, x64 ve arm64, 3 × 18/18, öz sınama 4/4 (koşu 51792758617, commit 62de177).
- **macOS: yalnız yerel gizli koşu, CI yok.** Aynı commit, bu Mac: 3 × 18/18, öz sınama 4/4, uygulama hiç öne gelmedi. İş akışının macOS işi yalnız v3'e itmede koşuyor.
- Özelliksiz derlemede sürücü yok (`ci/marker.sh`, dört CI işinde).

## Sayılar

| İşletim sistemi | Yer | Denetim | `query` ortanca (ms) | `island.query` ortanca (ms) | yerel `wait_for` denetim / uyanma |
|---|---|---|---|---|---|
| Linux x64 | CI | 3 × 18/18 | 0,30–0,35 | 0,72–0,75 | 2 / 1 |
| Linux arm64 | CI | 3 × 18/18 | 0,22–0,30 | 0,80–0,82 | 2 / 1 |
| Windows x64 | CI | 3 × 18/18 | 0,33–0,35 | 0,85–0,91 | 2 / 1 |
| Windows arm64 | CI | 3 × 18/18 | 0,30–0,34 | 0,90–0,94 | 2 / 1 |
| macOS (gizli) | **yerel, CI değil** | 3 × 18/18 | 0,28–1,13 | 22,7–24,7 | 2 / 1 |

Yoklayan kasıtlı hata aynı bekleyişte 38–58 denetim / 1 uyanma verdi ve yakalandı. macOS gizli kipte ada gidiş-dönüşünün ~25 ms olmasının nedeni ölçülmedi.

## Sorunlar

1. GPUI 0.3.0'da öğe ağacına genel yol yok; her öğe sınırlarını bir `canvas` ile yazıyor. Üründe her denetim aynı `test_id` yardımcısından geçmeli.
2. Girdi `AsyncApp::update_window` ile verilmeli; `WindowHandle<V>::update` içinden verilirse görünüm kendini yeniden kiralar.
3. macOS gizli pencere kendiliğinden kare çizmiyor; sürücü her işten sonra bir kare çizdiriyor.
4. `island.eval` CSP yüzünden köprünün barındırıcı → sayfa yoluyla (`evaluate_script`) giriyor; sonuç köprüden dönüyor.
5. Ada girdisi DOM düzeyinde (`isTrusted` false); IME ve odak geçişleri plan/10'un C takımına kalıyor.
6. Soket yerine loopback TCP + geçici evde belirteç (Rust std'de Windows için yerel soket/boru yok).
7. Windows'ta kopyalanmış soket tutamacı, özgün tutamaçta kaldırılan okuma süresini tutuyor; öz sınama bunu buldu, düzeltildi.
