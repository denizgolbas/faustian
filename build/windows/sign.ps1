# Authenticode-signs Faustian's Windows files when a certificate is given, and does nothing when
# none is (the build is then unsigned, and SmartScreen warns once on first start; see README.md).
#   FAUSTIAN_WIN_CERT_PFX       the code-signing certificate with its key, a .pfx in base64
#   FAUSTIAN_WIN_CERT_PASSWORD  its password
#   FAUSTIAN_WIN_TIMESTAMP_URL  optional; DigiCert's timestamp server by default
# Usage: sign.ps1 <file> [file ...]
param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Files)
$ErrorActionPreference = 'Stop'

if (-not $env:FAUSTIAN_WIN_CERT_PFX) {
  Write-Host "sign: no certificate (FAUSTIAN_WIN_CERT_PFX): $($Files.Count) file(s) left unsigned"
  exit 0
}

# signtool comes with the Windows SDK; the newest one installed is used.
$signtool = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
  Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $signtool) { throw 'signtool.exe was not found (Windows SDK)' }

$pfx = Join-Path ([IO.Path]::GetTempPath()) "faustian-sign-$PID.pfx"
[IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:FAUSTIAN_WIN_CERT_PFX))
try {
  $stamp = if ($env:FAUSTIAN_WIN_TIMESTAMP_URL) { $env:FAUSTIAN_WIN_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }
  foreach ($file in $Files) {
    & $signtool.FullName sign /fd sha256 /td sha256 /tr $stamp /f $pfx /p $env:FAUSTIAN_WIN_CERT_PASSWORD /d Faustian $file
    if ($LASTEXITCODE -ne 0) { throw "signing $file failed" }
    Write-Host "sign: signed $file"
  }
} finally {
  Remove-Item -Force $pfx -ErrorAction SilentlyContinue
}
