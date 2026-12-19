# Puts Faustian's icon and name inside Faustian.exe (the taskbar, Explorer and the Start menu read
# them from there) with Electron's rcedit, then signs it when a certificate is given (sign.ps1).
# rcedit is downloaded once into the build cache and checked against its known checksum.
# Usage: brand-exe.ps1 <folder holding Faustian.exe> <version> <cache folder>
param([string]$App, [string]$Version, [string]$Cache)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$RceditUrl = 'https://github.com/electron/rcedit/releases/download/v2.0.0/rcedit-x64.exe'
$RceditSha = '3E7801DB1A5EDBEC91B49A24A094AAD776CB4515488EA5A4CA2289C400EADE2A'
$rcedit = Join-Path $Cache 'rcedit-x64-2.0.0.exe'
if (-not (Test-Path $rcedit)) {
  New-Item -ItemType Directory -Force -Path $Cache | Out-Null
  Invoke-WebRequest -Uri $RceditUrl -OutFile "$rcedit.part"
  Move-Item -Force "$rcedit.part" $rcedit
}
if ((Get-FileHash -Algorithm SHA256 $rcedit).Hash -ne $RceditSha) { Remove-Item -Force $rcedit; throw 'rcedit does not match its checksum' }

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$exe = Join-Path $App 'Faustian.exe'
# A file version is four numbers: 0.2.0-beta.1 becomes 0.2.0.0.
$numeric = ($Version -replace '[^0-9.].*$', '')
$parts = @($numeric.Split('.') | Where-Object { $_ -ne '' })
while ($parts.Count -lt 4) { $parts += '0' }
$fileVersion = ($parts[0..3] -join '.')
& $rcedit $exe `
  --set-icon (Join-Path $root 'assets\icon.ico') `
  --set-file-version $fileVersion `
  --set-product-version $Version `
  --set-version-string 'ProductName' 'Faustian' `
  --set-version-string 'FileDescription' 'Faustian' `
  --set-version-string 'CompanyName' 'Faustian' `
  --set-version-string 'InternalName' 'Faustian' `
  --set-version-string 'OriginalFilename' 'Faustian.exe' `
  --set-version-string 'LegalCopyright' 'MIT License'
if ($LASTEXITCODE -ne 0) { throw 'rcedit failed' }
Write-Host "brand-exe: icon and version $Version in Faustian.exe"

& (Join-Path $PSScriptRoot 'sign.ps1') $exe
