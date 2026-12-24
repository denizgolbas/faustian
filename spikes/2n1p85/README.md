# S9: MSIX breakaway (2n1p85)

Atılacak deneme kodu. Soru: MSIX paketindeki bir uygulama, alt süreçlerini
`PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` / `BREAKAWAY_ENABLE_PROCESS_TREE` ile başlatırsa,
onların `npm i -g`, `pip install --user`, `setx` ve `gh` yazmaları gerçek profile mi düşer?

Sonuç ve ölçümler: [`plan/p0/s9-msix-breakaway.md`](../../plan/p0/s9-msix-breakaway.md).

## Parçalar

| Dosya | Ne yapar |
|---|---|
| `src/win.rs` | Tek exe, her rol: `launch` (paketli Faustian.exe), `hub` (faustiand), `term` (faustian-term, ConPTY), `probe`, `beat`. Bağımlılık yok; Win32 çağrıları elle bildirildi. |
| `msix/AppxManifest.xml` | A sonucunun manifesti: yalnızca `runFullTrust`, dışlama yok, MinVersion 10.0.17763.0. |
| `scripts/pack.ps1` | MakeAppx ile paketler, atılacak sertifikayla imzalar. |
| `scripts/checks.ps1` | T-0.7: §3.6'nın denetimleri. Paketin dışında koşar, gerçek profile bakar; her denetimin bayraksız kontrolü var. `results.json` ve `summary.md` yazar. |
| `.github/workflows/s9-msix.yml` | Windows x64 ve arm64 koşucularında derler, WACK'i koşar (arm64 paketi x64'te çapraz derlenir), kurar, denetimleri yönetici olarak ve yeni bir standart kullanıcı olarak koşar. |

## Koşmak

Yerel Windows gerekmez: `s9-msix` iş akışı her şeyi yapar, çıktılar `s9-x64` ve `s9-arm64`
yapıtlarındadır. Bir Windows makinesinde elle:

```powershell
cargo build --release
scripts\pack.ps1 -Exe target\release\s9.exe -Arch x64 -Version 0.0.1.0 -Out dist -Pfx test.pfx -PfxPassword …
Add-AppxPackage dist\FaustianPreview-s9-0.0.1.0-x64.msix
scripts\checks.ps1 -Out out -OutsideExe target\release\s9.exe
```

Betik gerçek profilde şunlara dokunur ve koşu başında siler: `%APPDATA%\npm` ve `%APPDATA%\Python`
("taze" koşularda klasörün tamamı), `%APPDATA%\GitHub CLI\hosts.yml` ve `config.yml`,
`%APPDATA%\S9Probe`, `HKCU\Software\S9Probe`, `HKCU\Environment` içinde `S9_SETX_*`. Bu yüzden
kendi makinenizde değil, atılacak bir makinede koşun.
